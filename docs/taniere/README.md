# Tanière

Administration de tout Plbls : comptes, droits, signalements, médias, machines, déploiement, sécurité. Estompe et Sablier gardent leur propre administration. Logo : [`logo/taniere.svg`](logo/taniere.svg).

```mermaid
flowchart LR
  A[Administrateur, par Tailscale] --> T[Tanière, port 8080]
  P[Tout le monde] -->|signalements seulement| T2[Tanière, port 8081]
  T -->|session et rôles| G[security]
  T -->|TANIERE_TOKEN| S[aegis, Entracte, Régie, Vigie, Grenier, Sentinelle]
  T -->|déploiements, composes et variables| C[Coolify]
  T -->|SSH| H[Serveur]
  T -->|deploy/, variables.toml et plbls.env| D[GitHub]
  T & T2 --> B[(Base taniere)]
  T -->|une connexion par demande| Q[(Serveurs PostgreSQL)]
```

| Où | Quoi |
|---|---|
| [`api/taniere`](../../api/taniere/README.md) | service Rust, sert aussi l'interface |
| [`web/taniere`](../../web/taniere/README.md) | interface Svelte |
| [`apps/taniere/android`](../../apps/taniere/android) | [appli Android](android.md) |
| [`openapi.yaml`](openapi.yaml) | routes, vérifiées par un test |
| [`deploy/applis/taniere.yml`](../../deploy/applis/taniere.yml) | compose et secrets |

## Entrée

- Il faut une session Plbls, le rôle Keycloak `TANIERE_ROLE` et la double authentification.
- Une session ouverte ne suffit pas : il faut aussi [déverrouiller Tanière](#verrou).
- Un rôle retiré ferme l'accès en 30 secondes. Passerelle injoignable : une personne déjà entrée garde l'accès 10 minutes.
- Une écriture exige l'`Origin` de Tanière.
- Les services ne reçoivent que les chemins listés dans `relais.rs`, et refusent leur administration à tout autre appelant.

## Verrou

```mermaid
flowchart LR
  O[Ouvrir Tanière] --> V{Verrou}
  V -->|clé d'accès| S[security vérifie]
  V -->|mot de passe et code A2F| S
  V -->|empreinte, dans l'appli Android| T
  S --> T[Ouverte pour cette session]
  T -->|TANIERE_VERROU_MINUTES sans geste, bouton Verrouiller, ou redémarrage| V
```

- Le serveur refuse toute lecture et toute action tant que le verrou est fermé (`401` `locked`). L'écran seul ne protège rien.
- Une action sensible exige en plus une preuve de moins de `TANIERE_PREUVE_MINUTES` (`403` `proof_required`) : l'interface la redemande, puis refait l'action. Ouvrir le verrou compte comme une preuve.
- Le mot de passe seul ne suffit jamais : le navigateur peut l'avoir enregistré.
- La clé d'accès demande l'empreinte, le visage ou le code PIN de l'appareil. Elle s'ajoute dans Plbls, Paramètres › Compte.
- Sans double authentification active, le mot de passe suffit pour en activer une. La garder active en plus de la clé d'accès.

| Perdu | Comment rentrer |
|---|---|
| La clé d'accès | mot de passe et code A2F |
| Le téléphone | le retirer dans Réglages › Téléphones. Pour rentrer : clé d'accès ; sinon se reconnecter à Plbls avec un code de secours et, dans les dix minutes, retirer puis réactiver la double authentification |
| Tout | console Keycloak : [supprimer *otp*](../security/keycloak.md#compte-depuis-plblsfr), puis la réactiver dans Plbls |

## Pages

| Page | Contenu |
|---|---|
| Accueil | ce qui attend une réponse, état des serveurs |
| Personnes › Comptes | accès, rôles, exceptions, retours, historique, [suspension](../aegis/fonctionnement.md#suspension) |
| Personnes › Rôles | un rôle, un interrupteur par service |
| Personnes › Retours | signalements (bugs, personnes, messages), idées de l'Atelier et demandes de suppression de compte |
| Médias › Demandes, Catalogue | demandes, titres, manquants, intros et fichiers écartés d'[Entracte](../entracte/README.md) |
| Médias › Téléchargements | file de Radarr et Sonarr (Entracte), tous les torrents ([Régie](../regie/README.md)) |
| Médias › Partage | cross-seeds, dépôts et fiche technique (Régie) |
| Médias › Serveur | activité d'Entracte, outils de Régie |
| Machines | NAS ([Grenier](../grenier/README.md)), surveillances ([Vigie](../vigie/README.md)), ménage Docker et proxy, ci-dessous |
| Services › État | un service à la fois : journal, démarrage, redémarrage, arrêt, commande, sauvegardes, ses variables, son compose |
| Services › Déploiement, Composes, Variables | Coolify, ci-dessous |
| Terminal | SSH du serveur, ci-dessous |
| Bases de données | serveurs PostgreSQL, ci-dessous |
| Sécurité | [Sentinelle](../sentinelle/README.md) : état, journal, adresses bannies, failles ; « Administration » : changements de droits |
| Réglages | administrateurs, composants |

## Signalements

Tout service peut en envoyer, avec la session de la personne : `POST /api/signalements`, puis une image par requête sur `/api/signalements/{id}/captures`. La personne relit les siens et la réponse. Une autre origine doit être dans `TANIERE_ALLOWED_ORIGINS`.

## Déploiement

```mermaid
flowchart LR
  E1[Étape 1 : services rapprochés, ensemble] -->|tout est passé| E2[Étape 2]
  E2 --> E3[Tanière, seule et en dernier]
  E1 -->|un échec| X[Arrêt]
```

Tanière note son départ avant de se redéployer. La nouvelle version termine le bilan. Si elle ne revient pas, passer par Coolify.

### Composes

```mermaid
flowchart LR
  D[deploy/ sur GitHub] --> K{Même sens ?}
  C[Compose dans Coolify] --> K
  K -->|non| L[Changements affichés]
  L -->|Enregistrer| W[Écrit dans Coolify, rien ne redémarre]
  W --> R[Déployer]
```

- Le dépôt fait foi : enregistrer remplace tout le compose de Coolify. Ce qui n'existe que dans Coolify est montré, et un service, un volume ou un réseau qui disparaît demande une confirmation.
- Le lien se fait par le nom : `deploy/applis/regie-api.yml` et la ressource `regie-api`, ou `plbls-regie`. Tanière ne crée pas de ressource.
- Une variable exigée (`${NOM:?…}`) sans valeur dans Coolify bloque l'enregistrement.
- Une valeur écrite en clair dans `environment` de Coolify est cachée, sauf si `variables.toml` la dit non secrète.

## Services

```mermaid
flowchart LR
  P[Services › État] -->|état, journal, démarrer, redémarrer, arrêter| T[Tanière]
  P -->|commande, après une preuve récente| T
  T -->|API| C[Coolify]
  C -->|tâche ponctuelle| D[Conteneur]
```

- Une commande passe par une tâche désactivée de Coolify, « Commande de Tanière », lancée une fois puis supprimée. Si la page se ferme avant la fin, la prochaine commande du même service la supprime. Une seule commande à la fois par service.
- Le journal de Tanière garde le service, le conteneur et le premier mot de la commande, jamais la suite.
- Arrêter un service retire ses conteneurs : leur journal est perdu. Sans security ou Keycloak, Tanière ne s'ouvre plus : redémarrer depuis Coolify.
- Tanière ne s'arrête pas elle-même : passer par Services › Déploiement.

### Sauvegarde des fichiers

```mermaid
flowchart LR
  V[Volume d'un service] -->|archive, sans copie locale| S[S3 réglé dans Coolify]
  B[Base PostgreSQL] -->|pg_dump, page Backups de Coolify| S
```

- « Sauvegarder » programme une copie du volume selon `TANIERE_SAUVEGARDE_FREQUENCE`, et en garde `TANIERE_SAUVEGARDE_COPIES`. Une sauvegarde déjà programmée dans Coolify n'est jamais changée.
- Arrêter une sauvegarde se fait dans Coolify. Y supprimer le programme efface aussi ses archives.
- Le service tourne pendant la copie. Le volume d'une base de données n'est donc pas proposé : une archive prise en marche peut être inutilisable.
- Les dossiers du serveur montés dans un conteneur ne sont pas listés, seulement les volumes nommés.
- Bases : Coolify ne laisse pas l'API lire ni régler les sauvegardes d'une base déclarée dans un compose. Dans Coolify, « Database selection » doit être sur « All databases » : sinon, avec une liste vide, seule la base de `POSTGRES_DB` ou de `POSTGRES_USER` est copiée.

## Serveur

| Action | Effet | Preuve récente |
|---|---|---|
| Faire le ménage | conteneurs arrêtés de Coolify, images inutilisées, cache de construction ; jamais les volumes ni les réseaux | non |
| Régler le ménage automatique | tout de suite, dans Coolify | oui |
| Lire ou enregistrer le compose du proxy | appliqué au redémarrage du proxy | oui |
| Redémarrer le proxy | tous les sites coupés quelques instants | oui |

- **Volumes dans le ménage automatique** : arrêter un service retire ses conteneurs, ses volumes comptent alors comme inutilisés et leurs données sont effacées. À laisser coupé.
- **Proxy qui ne repart pas** : Tanière est coupée aussi. Passer par le port de Coolify ou en SSH : Coolify garde les dix dernières configurations dans le dossier `backups` de son proxy.

## Variables

Coolify garde les valeurs. La liste vient de [`variables.toml`](../../variables.toml), lu sur GitHub. Une valeur absente de Coolify vient de `plbls.env`.

- **Secrets** : jamais envoyés avec la liste. Chaque lecture est journalisée. Une variable sans fiche est traitée comme un secret.
- **« Enregistrer »** écrit dans Coolify sans redémarrer. **« Redéployer »** écrit puis redémarre les services concernés. Une écriture ratée ne redémarre rien.
- Tanière ne voit pas un redéploiement fait dans Coolify : « Déjà redéployé » efface le rappel.
- Une variable marquée `perte` demande une confirmation.
- La dernière lecture reste en mémoire, jamais sur disque.

## Terminal

```mermaid
flowchart LR
  N[Page Terminal] -->|preuve récente, puis WebSocket| T[Tanière]
  T -->|clé de Tanière, réseau coolify| S[SSH du serveur]
  S -->|commandes tapées| J[Sentinelle, onglet Journal]
```

- Le terminal se ferme avec le verrou, en changeant de page, ou si le rôle est retiré. Ce qui y tourne s'arrête : lancer `tmux` avant une commande longue.
- `sudo` demande le mot de passe du compte, si le serveur est réglé ainsi.
- Tanière refuse un serveur dont l'empreinte a changé.
- Garder un accès SSH direct : si Tanière ou Docker est arrêté, ce terminal l'est aussi.

À faire une fois, sur le serveur, avec le compte que le terminal ouvrira. La clé ne sert que depuis le réseau `coolify`, et n'est affichée qu'ici :

```sh
reseau=$(sudo docker network inspect coolify -f '{{range .IPAM.Config}}{{.Subnet}} {{end}}' | xargs | tr ' ' ',')
d=$(mktemp -d) && ssh-keygen -q -t ed25519 -N '' -C taniere -f "$d/cle"
mkdir -p -m 700 ~/.ssh && printf '\nfrom="%s",restrict,pty %s\n' "$reseau" "$(cat "$d/cle.pub")" >> ~/.ssh/authorized_keys && chmod 600 ~/.ssh/authorized_keys
echo "TANIERE_SSH_HOTE=$(sudo docker network inspect coolify -f '{{(index .IPAM.Config 0).Gateway}}')"
echo "TANIERE_SSH_COMPTE=$(id -un)"
echo "TANIERE_SSH_CLE=$(base64 -w0 "$d/cle")"
echo "TANIERE_SSH_EMPREINTE=$(ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub | cut -d' ' -f2)"
rm -r "$d"
```

Les quatre lignes affichées vont dans les variables de la ressource `taniere`. Pour couper l'accès : retirer la ligne `taniere` de `~/.ssh/authorized_keys`.

## Bases de données

```mermaid
flowchart LR
  L[Lire bases, tables et lignes] --> RO[Connexion en lecture seule]
  M[Créer, modifier, supprimer, requête SQL] --> P{Preuve récente ?}
  P -->|non| V[Clé d'accès ou code] --> P
  P -->|oui| S[Exécution]
```

- Le serveur de `DATABASE_URL` est toujours là, avec le compte de Tanière. Les autres sont dans `TANIERE_POSTGRES_SERVEURS` : `nom=postgres://compte:motdepasse@hote:5432`, séparés par une espace, et joignables depuis un réseau de Tanière. Y remettre l'hôte de `DATABASE_URL` change son nom et son compte.
- Tanière peut ce que peut le compte. Créer une base demande `CREATEDB`.
- Une base encore utilisée par un service ne se supprime pas : arrêter le service d'abord.
- Plusieurs ordres envoyés ensemble passent tous ou aucun. Une requête s'arrête après `TANIERE_POSTGRES_SECONDES`.
- Aucune copie n'est faite avant une suppression.
- Le journal garde qui, où et le début de l'ordre (`DROP TABLE`), jamais les valeurs.

### Essai d'une sauvegarde

```mermaid
flowchart LR
  S[Dernière copie sur le S3] -->|import de Coolify| B[Base temporaire]
  R[Vrai serveur] -->|lecture seule| C{Mêmes bases ?}
  B -->|tables et lignes comptées| C
  C --> X[Résultat gardé, base temporaire supprimée]
```

- « Essayer cette copie » demande une preuve récente. Un seul essai à la fois.
- Seules les copies complètes (« All databases », `pg-dump-all-…gz`) sont proposées, 10 Gio au plus (limite de Coolify). La base `coolify` n'en fait pas partie.
- L'essai échoue si une base du serveur manque dans la copie, si elle y est vide, ou si PostgreSQL signale une erreur. Une base créée après la copie compte comme manquante.
- La base temporaire naît dans le projet `TANIERE_ESSAI_PROJET` de Coolify, avec la version du vrai serveur. Elle contient toutes les données, Keycloak compris, le temps de l'essai : elle n'est jamais publiée et son mot de passe est tiré au hasard.
- Rien n'est restauré s'il ne reste pas assez de place : la taille des bases, trois fois celle de la copie, et `TANIERE_ESSAI_DISQUE_GO`.
- Si Tanière redémarre pendant un essai, elle supprime la base temporaire en revenant.

## Mise en service

1. Keycloak : créer le rôle de realm `administrateur`, le donner aux administrateurs, qui activent leur double authentification dans Plbls.
2. Base `taniere` sur le PostgreSQL partagé (les tables sont créées au démarrage).
3. Vault, `secret/commun` : `TANIERE_TOKEN` (`openssl rand -hex 32`), puis dans les variables de la stack.
4. Coolify : un jeton d'API aux droits `read`, `read:sensitive`, `write`, `delete` et `deploy`, sur toutes les ressources de l'équipe (un jeton limité à des projets n'ouvre ni Machines › Serveur ni l'essai des sauvegardes), dans `COOLIFY_TOKEN`, et l'adresse de Coolify dans `TANIERE_COOLIFY_URL`,
   posés dans les variables de la ressource. Pas `COOLIFY_URL` : Coolify y écrit toujours l'adresse du service qu'il déploie, donc celle de Tanière.
   Sans eux, tout marche sauf la page Services.
5. GitHub : un jeton à accès précis, limité à ce dépôt, droit « Contents » en lecture seule, dans `TANIERE_DEPOT_TOKEN`. Sans lui, la page Variables et les composes sont fermés.
6. Domaines : `taniere.plbls.fr` vers `taniere` port 8080, joignable par Tailscale seulement ; `api.plbls.fr/taniere` vers le port 8081, public, chemin
   retiré comme pour les autres API.
   Dans Tailscale › DNS, ajouter un serveur de noms public limité à ce domaine, sinon l'appli Android échoue [sur certains réseaux 5G](../erreurs/taniere-android-ne-repond-pas.md).
7. Déployer security, aegis, puis Estompe, Sablier, Régie, Vigie, Grenier, Sentinelle et Tanière, puis `web`.

L'interface réutilise des fichiers de `web/socle` et `web/apps` : un changement fait là-bas n'arrive ici qu'à la prochaine version de Tanière.
