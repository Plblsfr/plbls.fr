# YouTube : erreur 153

- **Symptôme** : La vidéo refuse de se lire, surtout dans l'app.
- **Cause** : YouTube exige un `Referer`.
- **À faire** : Iframe officielle avec `referrerpolicy="strict-origin-when-cross-origin"`. Tester dans l'app, dont l'origine est `https://tauri.localhost`.
