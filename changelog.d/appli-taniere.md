- [x] Appli Android de Tanière. Elle s'ouvre avec l'empreinte, ou le code du téléphone, vérifiés par le serveur, et prévient quand Tailscale manque. Un téléphone perdu se retire dans Réglages. Non fait : mise à jour automatique de l'appli, clé d'accès dans l'appli. Non vérifié : vrai téléphone, APK signé.

## Note
Rien

## Déploiement
- Avant : créer la clé de signature et ses deux secrets GitHub, `TANIERE_KEYSTORE_B64` et `TANIERE_KEYSTORE_PASSWORD` (docs/taniere/android.md)
- Après : installer `Taniere.apk`, joint à la release, sur le téléphone
