# Développer Estompe

Architecture et conventions de la messagerie. Règles communes : [`AGENTS.md`](../../AGENTS.md). Erreurs déjà commises : [`docs/erreurs/`](../erreurs/README.md).

## Architecture

```mermaid
flowchart TB
  subgraph Applications
    W[Web et PWA]
    WIN[Windows, Mac et Linux]
    AND[Android]
  end
  subgraph Front["web/"]
    P[platform.ts : la seule interface avec la plateforme]
    C[plbls : menu, accueil, connexion]
    B[apps/estompe : messagerie, et ses blocks optionnels]
    S[socle : partagé par toutes les applications]
  end
  subgraph API["api/estompe"]
    A[estompe-api] --> BB["blocks/*"] --> K[core]
    A --> K
  end
  W & WIN & AND --> P --> C
  C --> B
  C --> S
  B --> S
  B <-->|REST et WebSocket| A
```

| Règle | Contrôle |
|---|---|
| `core` ne dépend d'aucun bloc. Un bloc déclare ceux dont il a besoin dans `Needs` | compilation |
| Un bloc porte le même nom des deux côtés. `BLOCK_<NOM>=false` le retire | `blocks` de `GET /me` |
| `socle` ne dépend d'aucune application, une application jamais d'une autre (sauf `ia`, de la messagerie) | `web/plbls/src/regles.test.ts` |
| Le front ne teste jamais la plateforme, il appelle `platform` | relecture |
| Toute route a une permission dans `catalogue.rs`, ou une exception motivée dans `HORS_PERMISSION` | tests `estompe-core` et `estompe-api` |

Ajouter un bloc : [`api/estompe/README.md`](../../api/estompe/README.md#ajouter-un-bloc). Après un changement du catalogue, régénérer sa page :

```sh
AEGIS_DOC=1 cargo test -p estompe-core catalogue::tests::documentation_a_jour
```

| Dossier | Contenu |
|---|---|
| `web/plbls/plateforme` | web : image nginx, CSP |
| `apps/estompe/windows`, `apps/estompe/android` | coques Tauri |
| `apps/estompe/linux` | app Linux : coque Electron et son front |
| `apps/estompe/macos` | front de l'app Mac, avec le `src-tauri` de Windows |
| `apps/estompe/crates/core` | code commun aux apps Tauri |
| `docs/estompe` | `openapi.yaml` (REST) et [`realtime.md`](realtime.md) (WebSocket) : toute route et tout évènement y figurent |

## Conventions

**État et temps réel**

- Un changement visible par d'autres part de l'API (`publishMessage`) et arrive dans `onEvent` de `store.svelte.ts`, avec son test dans `store.test.ts`.
- Les limites viennent du serveur, jamais du client.
- Dans une app Tauri, les appels à Keycloak et au gateway passent par Rust (`native_fetch`).

**Navigation et saisie**

- Ce qui s'ouvre se ferme par le bouton retour : `$effect(() => { if (ouvert) return fermableParRetour(() => (ouvert = false)) })`.
- Naviguer par `router`, jamais par `history` ni `location.hash`. Filtre, onglet et recherche vivent dans l'adresse. Un cadre qui défile porte `use:garderPlace`, un lien de retour `data-retour`.
- Boutons, modales, menus, confirmations, dates (`ChampDate`) : ceux de [`@plbls/ui-svelte`](../../packages/ui-svelte/COMPOSANTS.md). Jamais `window.confirm`, `alert` ni `prompt`.
- Un fichier s'enregistre par `telecharger()` ([téléchargements](telechargements.md)).

**Vocal et cinéma**

- Seul « Rejoindre » appelle `voice.join`. Un film entre micro coupé (`muet: true`).
- Un salon `cinema` est aussi vocal : tester `est_vocal` (API) ou `isVoiceKind` (front), jamais `kind == 'voice'`.
- Estompe ne sert aucune vidéo d'Entracte et ne garde aucune progression.
- La carte d'un badge se lit avec les droits de l'auteur du message, jamais ceux du lecteur.

**Lecteurs vidéo**

- Un seul composant, `Lecteur.svelte`. Une commande de plus passe par ses snippets, jamais par une copie de la barre.
- YouTube, Vimeo, Twitch, Dailymotion : une iframe pilotée par `postMessage`, jamais leur script. Un message ne compte que s'il vient de la bonne origine et de la bonne fenêtre. Twitch ne synchronise que le lancement.
