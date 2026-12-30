# Plbls : l'interface

Svelte 5, Vite et TypeScript. Le même code fait le site, la PWA et les apps Windows, Mac, Linux et Android.

```mermaid
flowchart TB
  P["plbls : menu, accueil, connexion, réglages, recherche"] --> A["apps : estompe, entracte, pellicule, tirelire, voyages, stats, ia"]
  P --> S["socle : code commun"]
  A --> S
  S --> U["@plbls/ui-svelte : composants"]
  T["taniere : administration"] -.->|réutilise| S & A & P
```

**Une dépendance va toujours vers le bas.** Une application n'en importe jamais une autre, sauf `ia` qui emprunte à `estompe`. `web/plbls/src/regles.test.ts` le vérifie.

## Commencer

```sh
nvm use && npm ci --prefix ../..
cp .env.example .env
npm run dev            # http://localhost:5173
npm run check          # types
npm test               # tests unitaires du front et des apps natives
npm run build
```

## Où regarder

| Besoin | Fichier |
|---|---|
| Liste des services | `src/services.ts`, seul fichier qui les nomme |
| Ce qu'un service peut offrir : onglets, recherche, reprise, partage, badges, hors ligne | `ServiceInscrit`, dans [`web/socle/registre.ts`](../socle/registre.ts) |
| Parler à la messagerie depuis un service | `web/socle/messagerie.ts` |
| Appels aux API | `web/socle/http.ts` |
| Adresses, routes, retour | `web/socle/lib/route.svelte.ts`, `retour.ts`, `historique.ts` |
| Ce qui change selon la plateforme | `web/socle/lib/platform.ts` |
| Lecteur vidéo commun | `web/socle/lecture/` |
| État et évènements de la messagerie | `web/apps/estompe/lib/store.svelte.ts` |
| Blocs optionnels de la messagerie | `web/apps/estompe/blocks/registry.ts` |
| Vocal | `web/apps/estompe/blocks/vocal/voice.svelte.ts` |
| Image nginx, `config.js`, CSP | `plateforme/docker/40-estompe-config.sh` |

Voir aussi : [apparence](../../docs/estompe/direction-artistique.md), [composants](../../packages/ui-svelte/README.md), [apps natives](../../docs/estompe/apps-natives.md), [Atelier](../../docs/estompe/atelier.md), [administration](../taniere/README.md).

## Ajouter

| Quoi | Comment |
|---|---|
| Une application | `web/apps/<nom>/service.ts`, l'inscrire dans `src/services.ts`, l'ajouter à `DETACHES` dans `src/regles.test.ts` |
| Un bloc de la messagerie | un dossier dans `web/apps/estompe/blocks/`, le même nom que dans l'API, et `BLOCKS` |
| Un comportement propre à une plateforme | une capacité facultative de `Platform`, codée dans le dossier de la plateforme. **Jamais de `if` sur la plateforme ailleurs** |
| Une page de réglages d'une plateforme | `slots.settingsPages` |
| Un élément d'interface | [chercher d'abord dans la bibliothèque](../../packages/ui-svelte/README.md#avant-de-créer) |
| Une page qui appelle une nouvelle route | sa réponse inventée dans `atelier/copie/donnees/` |

## Services

Chaque service a son API et son droit. Le menu l'affiche si son `GET /me` répond avec `permissions.access`. Sans adresse, ou s'il est en panne, il disparaît et le reste continue.

```mermaid
flowchart TD
  D[Démarrage] --> M["GET /me de chaque API"]
  M --> Q{Droits obtenus}
  Q -->|messagerie| R["Coquille complète, avec WebSocket"]
  Q -->|services sans messagerie| S["Phase « sections » : même coquille, sans WebSocket"]
  Q -->|un seul service| U[Il s'ouvre directement]
  Q -->|réseau absent| H["Phase « offline » : films et voyages gardés"]
```

| Dossier | API | Route | À savoir |
|---|---|---|---|
| `web/apps/estompe` | [`estompe`](../../api/estompe/README.md) | salons et messages | |
| `web/apps/entracte` | [`entracte`](../../docs/entracte/README.md) | `#/films` | le salon cinéma utilise le même lecteur ; « Épisode suivant » paraît au générique détecté, sinon dans les 2 dernières minutes |
| `web/apps/stats` | [`sablier`](../../docs/sablier/README.md) | `#/stats` | un battement part toutes les 30 s, seulement si la page est visible **et** a le focus ; un échec est ignoré |
| `web/apps/tirelire` | [`tirelire`](../../docs/tirelire/README.md) | `#/tirelire` | montants en centimes entiers, dates lues en UTC |
| `web/apps/pellicule` | [`pellicule`](../../docs/pellicule/README.md) | `#/pellicule` | dans les apps, une image se charge par `fetch` : `<img>` n'envoie pas le jeton |
| `web/apps/voyages` | [`escale`](../../docs/escale/README.md) | `#/voyages` | MapLibre chargé à la demande ; voyages gardés dans IndexedDB, la carte demande le réseau |
| `web/apps/ia` | aucune, tout est local | espace des apps installées | [IA locale](../../docs/estompe/ia-locale.md) |

Dans chaque application : `api.ts` pour les appels, `*.svelte.ts` pour l'état, les autres `.ts` pour les calculs purs et testés, `essais.ts` pour les données de test.

### Un service seul

`web/socle/solo/` ouvre un service sans le reste de Plbls : connexion, thème, installation. Son entrée est dans `web/apps/<application>/solo/`. Fait pour Pellicule, servie au chemin `PELLICULE_APP_CHEMIN` (vide : pas servie). Si Plbls est déjà installé, Chrome ne propose pas l'installation : passer par son menu.

## Navigation

| Largeur | Présentation |
|---|---|
| plus de 900 px | rail et panneau (`classique`), une colonne (`arbre`) ou barre en haut (`espaces`), selon `prefs.navigation` |
| moins de 900 px | un tiroir, et la barre Accueil, Menu, Recherche, Moi |

- **En-tête** : `Entete`, posé une fois par le service. Une page le complète avec `completerEntete(() => ({ … }))`.
- **Adresses** : toujours par `router`, jamais `history` ni `location.hash`. `go` ajoute une étape, `remplacer` non, `remonter(liste)` revient à la liste.
- **Filtre, onglet, période, recherche** : dans l'adresse, avec `router.regler({ q })`.
- **Garder sa place** : `use:garderPlace` sur le cadre qui défile.
- **Retour** ferme d'abord ce qui est ouvert. Tout ce qui se ferme par Échap s'inscrit :

```ts
$effect(() => { if (ouvert) return fermableParRetour(() => (ouvert = false)) })
```

## Image web

Une seule image pour tous les environnements : les adresses sont lues au démarrage du conteneur, qui écrit `config.js` et la CSP. Variables : [`variables.toml`](../../variables.toml), service `web`.

- La CSP n'autorise que ces adresses : une vidéo hébergée ailleurs ne se lit pas dans « Regarder ensemble ».
- HSTS est posé par le proxy, pas ici.
- `web/socle/vendor/plbls-ui` est une copie générée par `npm run ui:sync` : ne pas la modifier.

## Tests de bout en bout

| Commande | Vérifie |
|---|---|
| `npm run e2e` | la messagerie, avec le vrai backend, PostgreSQL et LiveKit |
| `npm run e2e:<service>` : `entracte`, `sablier`, `tirelire`, `pellicule` | la section, son droit, sa panne |
| `npm run e2e:pellicule-solo` | Pellicule seule |
| `npm run e2e:cinema` | mode cinéma sur téléphone |
| `npm run e2e:defilement` | longue conversation qui ne saute pas, tiroir tactile |
| `npm run e2e:atelier` | chaque page de l'Atelier |
| `npm run e2e:composants` | la vitrine des composants |

Seul `npm run e2e` a besoin de Rust et de Docker. Les autres simulent les API dans la page. Ajouter `-- --trace off` pour aller plus vite.

| Variable | Effet |
|---|---|
| `CHROMIUM_PATH` | navigateur à utiliser |
| `E2E_DATABASE_URL`, `E2E_LIVEKIT_BIN` | se passer de Docker ; la base est **recréée à chaque lancement** |
| `E2E_LOGS=1` | journaux du backend |
| `TIRELIRE_CAPTURES=<dossier>` | captures des écrans de Tirelire |
