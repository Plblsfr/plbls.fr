# Interface de Tanière

Front Svelte de l'administration, servi par [`api/taniere`](../../api/taniere/README.md). Pages et entrée : [`docs/taniere`](../../docs/taniere/README.md).

- `src/pages` : une page par entrée du menu ; `src/sections` : écrans propres à un service ; `src/lib` : appels, routes, droits, plateau.
- `$plbls` désigne `web/estompe/src`. La dépendance va dans un seul sens : Tanière réutilise des fichiers de l'app, l'app n'importe rien d'ici.
- Les composants viennent de `@plbls/ui-svelte` ; `src/app.css` ne porte que la mise en page.

```sh
npm run dev --workspace web/taniere   # /api transmis à 127.0.0.1:8104
npm run check --workspace web/taniere
npm test --workspace web/taniere
npm run e2e --workspace web/taniere   # Playwright, API simulée
```
