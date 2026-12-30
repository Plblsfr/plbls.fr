# @plbls/ui-svelte

Les composants Svelte 5 de Plbls, au-dessus de [`@plbls/ui`](../ui/README.md).

| Besoin | Où |
|---|---|
| Catalogue : props, exemples, classes CSS | [`COMPOSANTS.md`](COMPOSANTS.md), généré |
| Vitrine | `npm run vitrine --workspace packages/ui-svelte` (port 4310), ou Tanière › Réglages › Composants |
| Ce qui reste à remplacer dans les apps | [`DOUBLONS.md`](DOUBLONS.md) |

## Avant de créer

```mermaid
flowchart TD
  A[Besoin d'un élément] --> B{"Dans COMPOSANTS.md ou DOUBLONS.md ?"}
  B -->|oui| C[L'utiliser]
  B -->|presque| D["L'étendre : variante, prop, contenu"]
  B -->|non| E{Générique, ou fait une deuxième fois ?}
  E -->|oui| F[Le créer dans la bibliothèque]
  E -->|non| G[Le garder dans l'app]
```

Une deuxième copie ne s'écrit pas. Si elle ne peut pas être unifiée dans la même PR, l'ajouter à [`DOUBLONS.md`](DOUBLONS.md). La PR dit ce qui a été regardé.

## Utiliser

```ts
import '@plbls/ui-svelte/styles/jetons.css'
import '@plbls/ui-svelte/styles/kit.css'
import { Bouton, Segments, confirmer } from '@plbls/ui-svelte'
```

Les styles viennent après ceux de `@plbls/ui`, dans cet ordre. `ConfirmModal` et `ContextMenu` se montent une seule fois, à la racine de l'app : `confirmer()`, `saisir()`, `use:ctx` et `menuFrom()` les pilotent.

## Règles

- **Générique** : ni état d'une app, ni appel d'API.
- Noms et props en français, sauf les attributs HTML.
- Rôle ARIA, clavier, et libellé obligatoire sans texte visible.
- Couleur, rayon et ombre par un jeton de `jetons.css`.

| Nouveau | À fournir |
|---|---|
| Composant | un test, sa fiche dans `doc/fiches.ts`, sa démo `{#snippet demo<Nom>()}` dans `vitrine/Vitrine.svelte` |
| Classe `plbls-*` ou `v-*` | sa fiche dans `doc/classes.ts` |

`doc/doc.test.ts` échoue s'il manque quelque chose. Régénérer le catalogue :

```sh
DOC=1 npm test --workspace packages/ui-svelte
```
