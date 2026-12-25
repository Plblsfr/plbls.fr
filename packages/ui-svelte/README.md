# @plbls/ui-svelte

Bibliothèque de composants Svelte 5 des interfaces de plbls.fr. Elle porte les jetons de la direction artistique (thèmes « Papier »,
« Sépia », « Fusain », « Nuit » et OLED), le kit CSS (`v-*` et apparence des classes `plbls-*`) et les composants génériques : boutons, segments, interrupteur, champs,
alertes, états vides, surcouches (modal, confirmation, menu contextuel), icônes. Elle s'appuie sur `@plbls/ui` (styles de base et web
components `plbls-modal`, `toast`), qu'elle ne remplace pas.

- Catalogue de tous les composants, leurs props, un exemple et leurs règles d'accessibilité : [`COMPOSANTS.md`](COMPOSANTS.md) (généré).
- Vitrine vivante, avec les cinq thèmes : `npm run vitrine --workspace packages/ui-svelte` (port 4310). En production, la même vitrine
  est la section « Composants » de l'administration d'Estompe (`#/admin/composants`), visible avec la permission aegis
  `estompe:admin.components` (fermée par défaut) ; elle s'importe à la demande par `@plbls/ui-svelte/vitrine`.
- Doublons encore présents dans les apps et leur remplacement : [`DOUBLONS.md`](DOUBLONS.md).

Paquet privé du workspace npm, sans étape de build : `exports` pointe vers les sources (`src/index.ts`), compilées par le Vite de l'app.

## Utilisation

```json
"dependencies": { "@plbls/ui-svelte": "*" }
```

Styles, dans cet ordre, après ceux de `@plbls/ui` :

```ts
import '@plbls/ui-svelte/styles/jetons.css'
import '@plbls/ui-svelte/styles/kit.css'
```

Composants et utilitaires :

```svelte
<script lang="ts">
  import { Bouton, Segments, confirmer } from '@plbls/ui-svelte'
</script>
```

Formateurs : `octets`, `duree`, `pluriel` (même import). Classes utilitaires du kit, pour ce qui n'a pas besoin d'un composant :
`.v-actions` (rangée de boutons alignée à droite), `.v-sr` (texte pour lecteur d'écran seulement), `.v-ell` (une ligne, points de
suspension), `.v-mute` (texte gris), `.v-mono`.

`ConfirmModal` et `ContextMenu` se montent une seule fois, à la racine de l'app : `confirmer()`, `saisir()`, l'action `use:ctx` et `menuFrom()` les pilotent
depuis n'importe quel composant.

## Règles

- Un composant de la lib est générique : aucun état de l'app, aucun appel d'API, aucune dépendance vers une app. Ce qui lit le store
  d'une app (avatar, badge, lecteur) reste dans l'app.
- Noms et props en français (`valeur`, `label`, `ton`, `icone`), sauf les attributs HTML transmis tels quels.
- Accessibilité intégrée : rôle ARIA, libellé obligatoire pour ce qui n'a pas de texte visible, navigation au clavier.
- Un nouveau composant arrive avec un test (`src/composants/composants.test.ts` ou à côté du fichier), une fiche dans `doc/fiches.ts` et
  une démonstration `{#snippet demo<Nom>()}` dans `vitrine/Vitrine.svelte`. `doc/doc.test.ts` échoue si l'un manque ou si `COMPOSANTS.md`
  n'est plus à jour (`DOC=1 npm test --workspace packages/ui-svelte` le régénère).
- Les styles d'un composant sont dans son `<style>` ; ce qui sert hors des composants (classes `v-*`) est dans `kit.css`. Une couleur, un
  rayon ou une ombre passe par un jeton de `jetons.css`.

## Commandes

```bash
npm run check --workspace packages/ui-svelte    # svelte-check
npm test --workspace packages/ui-svelte         # vitest (composants, utilitaires, documentation)
npm run build --workspace packages/ui-svelte    # build de la vitrine (dist/vitrine)
npm run vitrine --workspace packages/ui-svelte  # vitrine en développement
```

En PR, le job `front` de `ci.yml` lance `check`, `test` et `build` dès que `packages/ui-svelte` change, et vérifie aussi `web/estompe`,
qui l'utilise.
