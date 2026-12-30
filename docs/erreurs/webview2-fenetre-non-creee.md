# App Windows : une fenêtre superposée ne se crée pas

- **Symptôme** : WebView2 refuse de créer la fenêtre par-dessus les jeux.
- **Cause** : Ses options diffèrent de celles de la fenêtre principale, alors qu'elles partagent le même environnement.
- **À faire** : Passer les options une seule fois, avant toute fenêtre, par `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`.
- **Où** : `apps/estompe/windows/src-tauri/src/webview2_options.rs`
