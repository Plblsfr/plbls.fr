# App Windows : curseur figé en plein écran vidéo

- **Symptôme** : L'image du curseur reste sur place alors que le pointeur bouge, avec une carte AMD.
- **Cause** : La composition directe de WebView2. Le lien avec le pilote AMD vient de rapports d'autres projets.
- **À faire** : Garder ensemble `--disable-direct-composition` et `--disable-skia-graphite`, seulement si un écran est branché sur une carte AMD. Cacher le curseur en CSS ne règle rien.
- **Où** : `webview2_options.rs`, PR 909
