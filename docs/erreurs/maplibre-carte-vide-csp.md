# Carte vide : le worker de MapLibre est refusé

- **Symptôme** : La carte reste vide, la console signale la CSP.
- **Cause** : MapLibre crée son worker en `blob:`, interdit par `worker-src 'self'`.
- **À faire** : Donner à `setWorkerUrl` le worker servi par l'app (`maplibre-gl-worker.mjs?worker&url`). Importer MapLibre à la demande, car jsdom n'a pas de WebGL. L'origine de `GEOPF_URL` va dans `connect-src` et `img-src` du web et des deux `tauri.conf.json`.
- **Où** : `Carte.svelte`
