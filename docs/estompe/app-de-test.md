# App de test Windows

« Estompe Test » essaie une branche à côté de l'app normale. Les deux s'installent et tournent en même temps.

```sh
npm ci
apps/estompe/windows/scripts/build-test-windows.sh EST-123   # un nom est obligatoire ; PROFILE=ci pour aller plus vite
```

L'installeur est dans `apps/estompe/windows/dist-test/` et, sous WSL, dans Téléchargements (`WINUSER` ou `DOWNLOADS` pour un autre dossier). SmartScreen avertit : « Informations complémentaires », puis « Exécuter quand même ».

| | Normale | Test |
|---|---|---|
| Identifiant, données, session | `fr.plbls.estompe` | `fr.plbls.estompe.test` |
| Mises à jour | oui | non : reconstruire |
| Signature | oui | non |

**Attention : elle utilise la vraie API.** Ce qu'on y écrit est réel. Pour une autre API, exporter `VITE_API_URL`, `VITE_GATEWAY_URL` et `VITE_KEYCLOAK_ISSUER` avant de construire.

Différences avec l'app normale : `apps/estompe/windows/src-tauri/tauri.test.conf.json`.
