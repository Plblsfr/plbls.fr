# Tanière

Interface d'administration de Plbls, sur `https://taniere.plbls.fr`. Elle réunit ce qui concerne tout Plbls : comptes, droits, signalements,
médias, machines, déploiement, sécurité. Un service qui a sa propre administration la garde : Entracte, Estompe (serveurs, badges, nouveautés, évènements, limites) et Sablier.
Plbls montre aux administrateurs un lien, avec le nombre de choses en attente.

| Où | Quoi |
|---|---|
| [`api/taniere`](../../api/taniere/README.md) | service Rust : entrée, relais vers les services, déploiements ; il sert aussi l'interface |
| [`web/taniere`](../../web/taniere/README.md) | interface Svelte, avec les composants `@plbls/ui-svelte` |
| [`openapi.yaml`](openapi.yaml) | routes, vérifiées par un test |
| [`deploy/taniere`](../../deploy/taniere/docker-compose.taniere.yml) | compose et secrets |
| [`logo/taniere.svg`](logo/taniere.svg) | logo |

## Entrée

Il faut la session de Plbls (cookie `__Secure-plbls_sid`), le rôle Keycloak `administrateur` (`TANIERE_ROLE`) et la double authentification
active. Tanière relit le compte et ses rôles au gateway, au plus toutes les 30 secondes : un rôle retiré ferme l'accès dans ce délai. Gateway injoignable :
une personne déjà entrée garde l'accès 10 minutes. aegis ne donne plus aucun droit d'administration ; ses rôles et ses permissions se règlent dans « Droits ».

Une écriture exige l'en-tête `Origin` de Tanière. Les apps natives n'ont pas ce cookie : elles ouvrent Tanière dans le navigateur.

## Relais

`/api/<service>/<chemin>` va vers aegis, Régie, Vigie, Grenier ou Sentinelle, par le réseau Docker, sur une liste fermée de chemins
(`relais.rs`). Le service reçoit `Authorization: Bearer <TANIERE_TOKEN>`, `X-Taniere-Sub` et `X-Taniere-Nom` ; il refuse son administration à tout
autre appelant. Tanière n'appelle ni Estompe ni Sablier.

## Signalements

Tanière n'est joignable que par Tailscale. Elle ouvre à part une porte publique, `https://api.plbls.fr/taniere` (port 8081), qui ne connaît que l'envoi et la
lecture de ses propres signalements, et le nombre en attente pour les administrateurs. L'administration n'existe pas sur cette porte.

N'importe quel service peut en envoyer un : `POST /api/signalements` avec la session de la personne (cookie, ou `Authorization: Bearer` pour les apps) et le nom du
`service`, puis une image par requête sur `/api/signalements/{id}/captures`. `TANIERE_SIGNALEMENTS_HEURE` par heure et par personne (5), `TANIERE_CAPTURES_MAX` images (5) de `TANIERE_CAPTURE_MO` Mo (10) au plus. Ils sont gardés dans la base
`taniere`. La personne relit les siens, leur état et la réponse par `GET /api/signalements` (dans Plbls : Réglages › Mes signalements). Un site ou une app d'une autre
origine doit être dans `TANIERE_ALLOWED_ORIGINS`.

## Suspendre un compte

Sur la fiche d'une personne. La suspension vaut pour tout Plbls : le compte est désactivé dans Keycloak et ses sessions sont fermées
([`docs/aegis`](../aegis/fonctionnement.md#suspension)). Un administrateur ne peut pas être suspendu.

## Pages

| Page | Contenu |
|---|---|
| Accueil | demandes d'accès, retours, pannes et alertes à traiter ; état des serveurs ; derniers évènements |
| Personnes | recherche ; fiche : services ouverts, rôles, historique, suspension |
| Droits | un rôle, qui le porte, un interrupteur par service. Une exception pour une seule personne se règle sur sa fiche |
| Retours | signalements de tous les services et idées de l'Atelier, avec réponse |
| Médias | outils (réglages, pannes, place sur les disques), téléchargements, cross-seeds, dépôts, fiche technique (Régie) |
| Machines | NAS (Grenier), surveillances (Vigie) |
| Déploiement | plateau ci-dessous |
| Variables | variables d'environnement de tous les services, ci-dessous |
| Sécurité, Journal | anomalies, failles et journaux (Sentinelle), changements de droits |
| Réglages | administrateurs, composants |

## Déploiement

Le plateau montre les services de Coolify. Deux services rapprochés partent ensemble, éloignés ils partent l'un après l'autre ; le bac du
bas garde ceux qui ne partent pas. L'ordre est repris du dernier déploiement. Au clavier : choisir un service, puis une étape dans la barre.

Tanière demande chaque déploiement à Coolify, attend sa réponse et ne lance l'étape suivante que si tout est passé. Un échec arrête la suite. « Arrêter
après cette étape » laisse finir l'étape en cours. Les vingt derniers déploiements sont gardés dans la base `taniere`. Tanière se redéploie aussi elle-même, toujours
seule et en dernier : elle note son départ dans sa base, la page attend son retour, et la nouvelle version termine le bilan. Si elle ne revient pas, Coolify reste le secours. Aucun accès à Docker n'est demandé.

## Variables

Coolify garde les valeurs, Tanière sert de passerelle. La liste vient de [`variables.toml`](../../variables.toml), lu dans la branche `TANIERE_DEPOT_BRANCHE` du dépôt
et complétée par les variables trouvées dans Coolify. Une variable que Coolify n'a pas prend sa valeur dans `plbls.env`, comme les services ;
sans valeur ni là ni là, elle est « à remplir » si le service l'exige.

- **Rapidité** : Coolify ne rend les variables que ressource par ressource. Tanière garde donc la dernière lecture en mémoire vive, jamais sur disque ni en base, et la prépare
  à son démarrage. La page s'affiche avec elle, puis se met à jour. Voir un secret ou écrire relit d'abord dans Coolify les services concernés. Le journal `variables lues` donne les durées
  depuis le début de la lecture (`liste_ms`, `coolify_ms`, `depot_ms`).
- **Secrets** : jamais envoyés avec la liste. L'œil les demande un par un, et chaque lecture est journalisée. Une variable absente du fichier est traitée comme un secret.
- **Changements** : gardés dans l'onglet jusqu'à « Enregistrer », qui les écrit dans Coolify sans rien redémarrer, ou « Redéployer », qui les écrit puis redémarre sans changer d'image
  tous les services dont les valeurs attendent, dans l'ordre du dernier déploiement. Si une écriture échoue, rien ne redémarre et le message dit ce qui est déjà enregistré.
- **En attente** : un service enregistré mais pas redémarré est signalé jusqu'à son redéploiement depuis Tanière. Tanière ne voit pas un redéploiement fait dans Coolify :
  « Déjà redéployé » efface alors le rappel. Le sien s'efface à son démarrage.
- **En double** : deux variables de même valeur se partagent (chacune garde son nom, une seule valeur à changer) ou se gardent séparées.
- **Rotation** : durée conseillée par `rotation_jours`, réglable par secret. Tanière rappelle, elle ne change rien seule.
- **Perte de données** : une variable marquée `perte` le dit, et demande une confirmation avant l'envoi.
- **Sites tiers** : liens des pages où se renouvellent les clés données par un autre site, saisis à la main.

Rotations, doublons décidés et sites tiers sont dans la base `taniere`, sans aucune valeur de variable.

## Mise en service

1. Keycloak : créer le rôle de realm `administrateur`, le donner aux administrateurs, qui activent leur double authentification dans Plbls.
2. Base `taniere` sur le PostgreSQL partagé (les tables sont créées au démarrage).
3. Vault, `secret/commun` : `TANIERE_TOKEN` (`openssl rand -hex 32`), puis dans les variables de la stack.
4. Coolify : un jeton d'API aux droits `read`, `read:sensitive`, `write`, `delete` et `deploy`, dans `COOLIFY_TOKEN`, et l'adresse de Coolify dans `TANIERE_COOLIFY_URL`,
   posés dans les variables de la ressource. Pas `COOLIFY_URL` : Coolify y écrit toujours l'adresse du service qu'il déploie, donc celle de Tanière.
   Sans eux, tout marche sauf les pages Déploiement et Variables.
5. GitHub : un jeton à accès précis, limité à ce dépôt, droit « Contents » en lecture seule, dans `TANIERE_DEPOT_TOKEN`. Sans lui, la page Variables est fermée.
6. Domaines : `taniere.plbls.fr` vers `taniere` port 8080, joignable par Tailscale seulement ; `api.plbls.fr/taniere` vers le port 8081, public, chemin
   retiré comme pour les autres API.
7. Déployer security, aegis, puis Estompe, Sablier, Régie, Vigie, Grenier, Sentinelle et Tanière, puis `web`.

## Version

Composant `taniere` : tag `taniere-vX.Y.Z` (image `ghcr.io/plblsfr/taniere`). L'interface réutilise des fichiers de `web/socle` et `web/apps` : une modification
faite là-bas n'arrive dans Tanière qu'à sa propre livraison.
