# Tanière

Interface d'administration de Plbls, sur `https://taniere.plbls.fr`. Tout ce qui s'administrait dans Plbls est ici, sauf Entracte, qui garde
sa propre administration. Plbls n'a plus qu'un lien, avec le nombre de choses en attente, montré aux administrateurs.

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

`/api/<service>/<chemin>` va vers Estompe, Régie, Sablier, Vigie, Grenier ou Sentinelle, par le réseau Docker, sur une liste fermée de chemins
(`relais.rs`). Le service reçoit `Authorization: Bearer <TANIERE_TOKEN>`, `X-Taniere-Sub` et `X-Taniere-Nom` ; il refuse son administration à tout
autre appelant. aegis est joint à travers Estompe (`/admin/acces/*`), qui ajoute les pseudos.

## Pages

| Page | Contenu |
|---|---|
| Accueil | demandes d'accès, retours, pannes et alertes à traiter ; état des serveurs ; derniers évènements |
| Personnes | recherche ; fiche : services ouverts, rôles, badges, statistiques, historique, suspension |
| Droits | un rôle, qui le porte, un interrupteur par service. Une exception pour une seule personne se règle sur sa fiche |
| Retours | signalements et idées de l'Atelier, réponse envoyée par messagerie |
| Contenu | nouveautés, évènements, badges, messages de Plbls, trophées, statistiques, serveurs |
| Médias | santé, téléchargements, dépôts, fiche technique (Régie) |
| Machines | NAS (Grenier), surveillances (Vigie) |
| Déploiement | plateau ci-dessous |
| Sécurité, Journal | anomalies, failles et journaux (Sentinelle), actions d'administration, erreurs |
| Réglages | limites, administrateurs, configuration, composants |

## Déploiement

Le plateau montre les services de Coolify, sauf Tanière. Deux services rapprochés partent ensemble, éloignés ils partent l'un après l'autre ; le bac du
bas garde ceux qui ne partent pas. L'ordre est repris du dernier déploiement. Au clavier : choisir un service, puis une étape dans la barre.

Tanière demande chaque déploiement à Coolify, attend sa réponse et ne lance l'étape suivante que si tout est passé. Un échec arrête la suite. « Arrêter
après cette étape » laisse finir l'étape en cours. Les vingt derniers déploiements sont gardés dans la base `taniere`. Tanière se redéploie depuis Coolify, qui reste
le secours si elle ne répond plus. Aucun accès à Docker n'est demandé.

## Mise en service

1. Keycloak : créer le rôle de realm `administrateur`, le donner aux administrateurs, qui activent leur double authentification dans Plbls.
2. Base `taniere` sur le PostgreSQL partagé (les tables sont créées au démarrage).
3. Vault, `secret/commun` : `TANIERE_TOKEN` (`openssl rand -hex 32`), puis dans les variables de la stack.
4. Coolify : un jeton d'API aux droits `read` et `deploy` seulement, dans `COOLIFY_TOKEN`, et l'adresse de Coolify dans `TANIERE_COOLIFY_URL`,
   posés dans les variables de la ressource. Pas `COOLIFY_URL` : Coolify y écrit toujours l'adresse du service qu'il déploie, donc celle de Tanière.
   Sans eux, tout marche sauf la page Déploiement.
5. Domaine `taniere.plbls.fr` vers `taniere` port 8080 (DNS et reverse proxy).
6. Déployer aegis, Estompe, Régie, Sablier, Vigie, Grenier et Sentinelle, puis Tanière, puis `web`, dans la même livraison : dès qu'un service est à
   jour, il refuse l'ancienne administration de Plbls. `AEGIS_TOKEN_REGIE`, `AEGIS_TOKEN_VIGIE`, `AEGIS_TOKEN_GRENIER` et `AEGIS_TOKEN_SENTINELLE` ne servent plus.

## Version

Composant `taniere` : tag `taniere-vX.Y.Z` (image `ghcr.io/plblsfr/taniere`). L'interface réutilise des fichiers de `web/estompe/src` : une modification
faite là-bas n'arrive dans Tanière qu'à sa propre livraison.
