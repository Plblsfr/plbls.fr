# Sentinelle

Rassemble les journaux de tous les services et du VPS, repère les erreurs et les intrusions, prévient les administrateurs. Tout s'affiche dans [Tanière](../taniere/README.md), pages « Sécurité » et « Journal ». Logo : [`logo/sentinelle.svg`](logo/sentinelle.svg).

```mermaid
flowchart LR
  B[Backends Rust] -->|lignes de journal| S[sentinelle-api]
  K[Keycloak] -->|connexions| G[security] --> S
  V[Agent du VPS, chaque minute] --> S
  A[Analyse du matin : failles, pages internes, certificats] --> S
  S -->|chaque minute| R{Règles}
  R -->|alerte| E[Message Plbls aux administrateurs]
  S --> T[Tanière]
```

| Où | Quoi |
|---|---|
| [`api/sentinelle`](../../api/sentinelle/README.md) | API Rust, règles dans `regles.rs` |
| [`openapi.yaml`](openapi.yaml) | routes |
| `api/commun/src/journal.rs` | envoi, côté services |
| `scripts/sentinelle/vps.sh` | agent du VPS |
| `scripts/sentinelle/analyser.mjs` | failles, pages internes, certificats |
| `web/taniere/src/sections/sentinelle` | interface |

La disponibilité des sites est suivie par [Vigie](../vigie/README.md), le NAS par [Grenier](../grenier/README.md).

## Règles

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

« Administrateur » : qui a fait une action d'administration ou lu le journal depuis 30 jours. Les alertes d'une même minute sont groupées. Sentinelle ne bloque personne d'elle-même : une adresse IP peut être partagée.

## Bannir une adresse

Depuis une ligne du Journal, une anomalie ou la liste de la page Sécurité. Deux blocages : Cloudflare sur tous les sites du domaine, et CrowdSec sur les ports du VPS qui ne passent pas par Cloudflare. L'agent du VPS accorde CrowdSec avec la liste chaque minute, sous le motif `taniere`, sans toucher à ses autres décisions.

| Cas | Effet |
|---|---|
| Adresse Tailscale ou privée | refusée |
| Adresse d'où un administrateur s'est connecté | demande une seconde confirmation |
| IPv6 | bannie avec son réseau `/64` |
| Cloudflare injoignable ou pas réglé | « En attente », nouvel essai chaque minute |
| CrowdSec absent du VPS | seul Cloudflare bloque |

CrowdSec ne bloque que par son bouncer de pare-feu (`cscli bouncers list`), qui doit couvrir la chaîne `DOCKER-USER` pour les ports publiés par Docker.

## À savoir

- L'envoi ne ralentit jamais un service. Sentinelle arrêtée, les lignes attendent en mémoire, 10 000 au plus.
- Un service qui plante peut garder ses dernières secondes dans Docker seulement.
- **Jamais envoyés** : le corps des messages, l'identifiant tapé lors d'un échec de connexion.
- **Commandes tapées sur le VPS**, si `auditd` y est : en entier, comptes `uid` 1000 et plus, `sudo` compris. Les mots de passe reconnus sont masqués avant l'envoi ; un secret écrit d'une façon inhabituelle peut passer. La trace complète reste dans `/var/log/audit`, lisible par `root`.
- Absents des commandes : celles du shell lui-même (`cd`, `echo`), ce que lance un script ou un éditeur, et le détail au-delà de 500 par minute. Compte d'un outil qui se connecte sans terminal, à ignorer : `SENTINELLE_COMPTES_AUTOMATIQUES`, noms séparés par des espaces, dans `/etc/sentinelle-vps.env`.
- N'envoient rien : `dictee`, Redis, LiveKit, nginx et les autres images tierces.
- « Adresse connue » ou « Nouvelle adresse », dans le journal : d'après les connexions réussies encore gardées, SSH d'un côté, comptes de l'autre.
- L'agent nomme les appareils Tailscale par `tailscale status` ; sans Tailscale, l'adresse reste seule. La durée d'une connexion SSH demande `UsePAM yes`.
- Une mise à jour du système peut déclencher une alerte. Un intrus `root` peut arrêter l'agent : son silence est alors signalé.
- Les dépendances Gradle ne sont pas analysées. Pages et domaines surveillés : `PRIVEES` et `DOMAINES` d'`analyser.mjs`.
- Les résultats de l'analyse ne sont pas écrits dans les journaux GitHub, qui sont publics.
- Conservation : 7 jours, 30 pour les refus, les erreurs et les anomalies. Changer une durée : aussi dans `web/plbls/public/confidentialite.html`.
- Si Sentinelle s'arrête, rien ne part : surveiller son `/healthz` avec Vigie.

## Mise en service

1. Compte et base à part sur le PostgreSQL partagé (les tables sont créées au démarrage), avec le mot de passe de `SENTINELLE_DATABASE_PASSWORD` :

   ```sql
   CREATE ROLE sentinelle LOGIN PASSWORD '…';
   CREATE DATABASE sentinelle OWNER sentinelle;
   REVOKE CONNECT ON DATABASE sentinelle FROM PUBLIC;
   ```

   Sans effet contre le compte `plbls` s'il est superutilisateur de PostgreSQL (`\du`) : lui retirer ce droit.
2. Dans Vault et dans les variables de la stack : `SENTINELLE_DATABASE_PASSWORD` et `SENTINELLE_ANALYSE_TOKEN` (`secret/sentinelle`),
   `SENTINELLE_TOKEN` et `TANIERE_TOKEN` (`secret/commun`), de longues valeurs aléatoires. Tous les backends Rust lisent `SENTINELLE_TOKEN` : redéployer toute la stack.
   Pour bannir : `CLOUDFLARE_BLOCAGE_TOKEN`, un jeton limité à « Zone › Firewall Services › Edit » du domaine, et `CLOUDFLARE_ZONE_ID`.
3. Route `api.plbls.fr/sentinelle` vers `sentinelle-api` port 8080, chemin retiré avant de transmettre. La réception des journaux répond 404 à travers elle.
4. Keycloak : enregistrement des évènements et rôle `view-events` ([`docs/security/keycloak.md`](../security/keycloak.md#évènements)).
5. VPS, avec `jq`, `curl` et `auditd` installés, en `root`, depuis une copie du dépôt :

   ```bash
   install -D -m 755 scripts/sentinelle/vps.sh /opt/sentinelle-vps/vps.sh
   install -m 644 scripts/sentinelle/{vps,commandes}.jq /opt/sentinelle-vps/
   install -m 644 deploy/sentinelle/vps/sentinelle-vps.{service,timer} /etc/systemd/system/
   install -m 640 deploy/sentinelle/vps/sentinelle-vps.rules /etc/audit/rules.d/ && augenrules --load
   (umask 077 && read -rsp 'SENTINELLE_TOKEN : ' j && echo "SENTINELLE_TOKEN=$j" > /etc/sentinelle-vps.env)
   systemctl daemon-reload && systemctl enable --now sentinelle-vps.timer
   systemctl start sentinelle-vps.service && systemctl status sentinelle-vps.service --no-pager
   ```

   Il écrit à `127.0.0.1:8103`, publié par le compose sur la machine seulement.
6. GitHub, environnement `packages` : secrets `SENTINELLE_ANALYSE_TOKEN` (la valeur de Vault) et `SENTINELLE_PACKAGES_TOKEN` (jeton classique `read:packages` seulement),
   puis lancer `sentinelle-analyse` à la main une fois.
