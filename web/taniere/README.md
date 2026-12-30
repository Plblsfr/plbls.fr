# Interface de Tanière

Front Svelte de l'administration, servi par [`api/taniere`](../../api/taniere/README.md). Pages et entrée : [`docs/taniere`](../../docs/taniere/README.md).

- `src/pages` : une page par entrée du menu ; `src/sections` : écrans propres à un service ; `src/lib` : appels, routes, droits, plateau.
- `$socle` désigne `web/socle`, `$apps` désigne `web/apps`. La dépendance va dans un seul sens : Tanière réutilise leurs fichiers, eux n'importent rien d'ici.
- Les composants viennent de `@plbls/ui-svelte` ; `src/app.css` ne porte que la mise en page.

```sh
npm run dev --workspace web/taniere   # /api transmis à 127.0.0.1:8104
npm run check --workspace web/taniere
npm test --workspace web/taniere
npm run e2e --workspace web/taniere   # Playwright, API simulée
```
