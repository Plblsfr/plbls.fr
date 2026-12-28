# Sentinelle

Rassemble les journaux de tous les backends Rust de plbls.fr et du VPS, y repère les erreurs, les accès anormaux et les signes d'intrusion, liste les
failles connues, prévient les administrateurs, et montre le tout dans l'Administration d'Estompe. Routes : [`openapi.yaml`](openapi.yaml). Code : [`api/sentinelle`](../../api/sentinelle/README.md).
La disponibilité des sites est suivie par Vigie, le NAS par Grenier.

## Envoi

Chaque service envoie lui-même ses lignes (« Journaux » de [`deploy/README.md`](../../deploy/README.md)) à `POST /internal/logs`, par le réseau interne,
par lots de 500 lignes ou toutes les 5 secondes, avec `SENTINELLE_TOKEN`. Sentinelle n'a aucun accès à Docker.

- L'envoi ne ralentit jamais un service : au plus 10 000 lignes attendent en mémoire, les suivantes restent seulement dans les journaux de Docker.
- Si Sentinelle est arrêtée, le lot est renvoyé toutes les 10 secondes ; un lot reçu mais dont la réponse s'est perdue peut arriver deux fois.
- Les lignes des dernières secondes avant l'arrêt ou le plantage complet d'un service peuvent ne rester que dans Docker.
- Le détail des échanges d'Estompe (corps des messages courts) n'est jamais envoyé : seule la ligne de la requête l'est.
- N'envoient rien : `dictee` (réseau isolé), Redis, LiveKit, nginx et les autres images tierces.

Chaque service envoie au moins un battement par minute : celui qui se tait est repéré.

Types suivis, reconnus au champ `target` :

| Type | Source |
|---|---|
| `connexion` | `security` relève chaque 30 secondes les évènements de Keycloak : connexions réussies ou ratées, mot de passe, e-mail, double authentification et clés d'accès changés, compte bloqué. L'identifiant tapé lors d'un échec n'est jamais écrit |
| `action` | actions d'administration d'Estompe et changements de permissions d'aegis : qui, quoi, sur quoi |
| `consultation` | qui a lu le journal de Sentinelle, avec quels filtres |
| `vps` | agent du VPS, ci-dessous |

## VPS

`scripts/sentinelle/vps.sh`, lancé chaque minute par systemd en `root`, sans accès à Docker, envoie :

- les connexions SSH réussies, le nombre d'échecs et leurs adresses principales, les commandes `sudo` (programme seulement, sans arguments) ;
- tout changement des comptes, des mots de passe, des groupes d'administration, des clés SSH autorisées, de la configuration SSH, `sudo` et PAM, des tâches
  planifiées, des services systemd, et tout nouveau port ouvert au-delà de la machine.

Une mise à jour du système ou un nouveau service déployé peut donc produire une alerte. Un intrus qui devient `root` peut arrêter l'agent : son silence est
alors signalé au bout de 10 minutes. Ce qui se passe dans les conteneurs n'est pas vu.

## Failles connues et vue d'Internet

`.github/workflows/sentinelle-analyse.yml` (`scripts/sentinelle/analyser.mjs`) passe Trivy chaque matin sur tous les `Cargo.lock` et `package-lock.json` (services,
fronts, apps) et sur chaque image du compose (`:latest`), puis vérifie de l'extérieur que les pages internes ne répondent pas et que les certificats ont plus
de 14 jours devant eux. Seules les failles graves et critiques sont envoyées ; rien n'est écrit dans les journaux du workflow, publics.
Les dépendances Gradle ne sont pas analysées. Page ou domaine à surveiller : `PRIVEES` et `DOMAINES` du script.

## Anomalies

Cherchées chaque minute. Une anomalie du même sujet revenue en moins d'une heure prolonge la précédente ; elle est « en cours » tant que sa dernière
ligne a moins de 15 minutes. Les règles sont dans `api/sentinelle/src/regles.rs`.

| Règle | Seuil | Alerte |
|---|---|---|
| Plantage (`crash`) | une panique d'un service | oui |
| Erreurs (`errors`) | 10 réponses 5xx d'un même service en 5 minutes | oui |
| Refus répétés (`refused`) | 30 réponses 401, 403 ou 429 à une même adresse IP en 10 minutes, tous services confondus | oui |
| Recherche de pages (`scan`) | 20 adresses inconnues différentes demandées par une même adresse IP en 10 minutes | non |
| Compte visé (`password`) | 10 connexions ratées au même compte en 10 minutes | oui |
| Mots de passe essayés (`password_ip`) | 15 connexions ratées depuis la même adresse IP en 10 minutes | oui |
| Nouvelle adresse (`new_ip`) | un administrateur se connecte depuis une adresse IP jamais vue en 30 jours | oui |
| Moyen de connexion (`credential`) | mot de passe, e-mail, double authentification ou clé d'accès d'un administrateur changé | oui |
| Volume (`volume`) | un compte fait 5000 requêtes en une heure, et 5 fois plus que sa plus forte heure des 7 derniers jours | oui |
| Silence (`silence`) | un service, ou le VPS, n'envoie plus rien depuis 10 minutes | oui |
| VPS (`vps`) | un changement sensible, ou une commande `sudo` refusée | oui |
| SSH (`ssh`) | connexion SSH réussie depuis une adresse IP jamais vue en 30 jours | oui |
| Faille (`flaw`) | nouvelle faille critique corrigeable, page interne ouverte ou certificat à moins de 7 jours | oui |

« Administrateur » : un compte qui a fait une action d'administration ou lu le journal dans les 30 derniers jours.

Une alerte est un message de Plbls, avec notification, aux comptes `aegis:admin`. Les alertes d'une même minute sont groupées ; si Estompe est arrêtée, elles
partent à son retour. Sentinelle ne bloque personne : une adresse IP partagée (entreprise, opérateur mobile) peut dépasser un seuil sans malveillance.
Si Sentinelle elle-même s'arrête, rien ne part : surveiller `https://api.plbls.fr/sentinelle/healthz` avec Vigie.

## Affichage et conservation

La section « Sécurité » de l'Administration (`https://plbls.fr/#/admin/sentinelle`) apparaît avec la permission aegis `sentinelle:admin` (fermée par
défaut), si l'image web a `SENTINELLE_PUBLIC_URL` : anomalies, erreurs fréquentes, activité de chaque service, failles connues, et journal filtrable par
service, type, gravité, texte, adresse IP, compte ou requête. Code : `web/estompe/src/sections/sentinelle`.

Les lignes courantes sont gardées 7 jours ; les refus, les erreurs, les types suivis ci-dessus et les anomalies 30 jours. Changer une durée : aussi dans
`web/estompe/public/confidentialite.html`.

## Mise en service

1. Compte et base à part sur le PostgreSQL partagé (les tables sont créées au démarrage), avec le mot de passe de `SENTINELLE_DATABASE_PASSWORD` :

   ```sql
   CREATE ROLE sentinelle LOGIN PASSWORD '…';
   CREATE DATABASE sentinelle OWNER sentinelle;
   REVOKE CONNECT ON DATABASE sentinelle FROM PUBLIC;
   ```

   Sans effet contre le compte `plbls` s'il est superutilisateur de PostgreSQL (`\du`) : lui retirer ce droit.
2. Dans Vault et dans les variables de la stack : `AEGIS_TOKEN_SENTINELLE`, `SENTINELLE_DATABASE_PASSWORD` et `SENTINELLE_ANALYSE_TOKEN` (`secret/sentinelle`),
   `SENTINELLE_TOKEN` (`secret/commun`), de longues valeurs aléatoires. Tous les backends Rust lisent `SENTINELLE_TOKEN` : redéployer toute la stack.
3. Route `api.plbls.fr/sentinelle` vers `sentinelle-api` port 8080, chemin retiré avant de transmettre. La réception des journaux répond 404 à travers elle.
4. Permission `sentinelle:admin` dans Administration › accès d'Estompe.
5. Keycloak : enregistrement des évènements et rôle `view-events` ([`docs/security/keycloak.md`](../security/keycloak.md#évènements)).
6. VPS, avec `jq` et `curl` installés, en `root`, depuis une copie du dépôt :

   ```bash
   install -D -m 755 scripts/sentinelle/vps.sh /opt/sentinelle-vps/vps.sh
   install -m 644 scripts/sentinelle/vps.jq /opt/sentinelle-vps/
   install -m 644 deploy/sentinelle/vps/sentinelle-vps.{service,timer} /etc/systemd/system/
   (umask 077 && read -rsp 'SENTINELLE_TOKEN : ' j && echo "SENTINELLE_TOKEN=$j" > /etc/sentinelle-vps.env)
   systemctl daemon-reload && systemctl enable --now sentinelle-vps.timer
   systemctl start sentinelle-vps.service && systemctl status sentinelle-vps.service --no-pager
   ```

   Il écrit à `127.0.0.1:8103`, publié par le compose sur la machine seulement.
7. GitHub, environnement `packages` : secrets `SENTINELLE_ANALYSE_TOKEN` (la valeur de Vault) et `SENTINELLE_PACKAGES_TOKEN` (jeton classique `read:packages` seulement),
   puis lancer `sentinelle-analyse` à la main une fois.
