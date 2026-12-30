# @plbls/ui

Les bases du style de Plbls, sans framework : jetons en variables CSS, classes `plbls-*`, web components. Règles : [`DESIGN_SYSTEM.md`](DESIGN_SYSTEM.md).

```mermaid
flowchart LR
  S["src : SCSS et JS"] -->|npm run build| D[dist]
  D -->|npm run ui:sync| V["web/socle/vendor/plbls-ui, versionné"]
  V --> A[Applications]
  U["@plbls/ui-svelte : composants Svelte"] --> A
```

**Après un changement ici : `npm run ui:sync` à la racine, et commiter la copie.** `npm run ui:check` échoue sinon.

## Utiliser

```html
<html data-theme="auto">
<link rel="stylesheet" href="plbls-ui.min.css" />
<script type="module" src="plbls-ui.esm.min.js"></script>

<button class="plbls-button plbls-button--contour">Envoyer</button>
<plbls-modal id="m" title="Confirmer ?">…</plbls-modal>
```

```js
import { toast, setTheme } from '@plbls/ui'
toast.success('Enregistré')
setTheme('dark') // light, dark ou auto, mémorisé
```

En SCSS : `@use '@plbls/ui/scss'`, ou `@plbls/ui/scss/tokens` pour les jetons seuls.

## Web components

Tous en DOM léger : les classes CSS s'y appliquent.

| Balise | Attributs, propriétés | Évènement |
|---|---|---|
| `plbls-modal` | `open`, `title` | `plbls-close` |
| `plbls-dropdown-menu` | enfants `data-action`, `slot="trigger"` | `plbls-action` |
| `plbls-tabs` | tablist en enfant | `plbls-change` |
| `plbls-otp-input` | `length`, `error` | `plbls-complete` |
| `plbls-pagination` | `page`, `total`, `controlled` | `plbls-change` |
| `plbls-data-table` | `caption`, `.columns`, `.rows` | `plbls-row-click` |
| `plbls-dropzone` | `accept`, `multiple`, `text` | `plbls-files` |
| `plbls-copy-field` | `label`, `value` | |
| `plbls-password-strength` | `value`, ou `for="id-du-champ"` | |
| `plbls-toast-container` | `toast.show(texte, type, durée, { action, onclose })`, durée 0 : reste affiché | |

## Développer

```sh
npm run build --workspace packages/ui
npm run serve --workspace packages/ui   # vitrine : http://localhost:4300/docs/
```

La livraison joint `plbls-ui-vX.Y.Z.zip` et `.tgz` à la release GitHub, pour un projet extérieur.
