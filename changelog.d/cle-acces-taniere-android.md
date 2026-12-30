- [x] Clé d'accès dans l'appli Android de Tanière. L'appli accepte les clés d'accès à la connexion et au verrou. Page de connexion : bouton « Se connecter » à sa place, apostrophes, textes en français, sélecteur de thème dans son cadre. Non vérifié : sur un vrai téléphone.

## Note
- Correction : Connexion : la page de connexion s'affiche correctement sur téléphone et tout en français.

## Déploiement
- Avant : Keycloak › Authentication › Policies › Webauthn Passwordless Policy › Extra origins, ajouter la ligne ci-dessous
  ```
  android:apk-key-hash:tDlcu2bX-TPJGEjt0CrK3HtnsXNsx7L8GG2hkPFxUzE
  ```
- Avant : Keycloak › Realm settings › Localization, activer Internationalization, langue par défaut fr
- Après : installer le nouveau `Taniere.apk` sur le téléphone
