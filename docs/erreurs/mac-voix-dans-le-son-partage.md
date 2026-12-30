# Mac : la voix des participants part dans le son partagé

- **Symptôme** : partage de l'écran avec le son, les autres s'entendent.
- **Cause** : le son d'une page est joué par un processus de WebKit, pas par l'app. ScreenCaptureKit ne le retire ni avec `excludesCurrentProcessAudio`, ni en excluant l'app du filtre (essayé sur macOS 15 et 26).
- **À faire** : captation Core Audio (`CATapDescription`) sans les processus dont l'app est responsable, liste relue chaque seconde.
- **Contrôle** : `son_de_plbls_absent_du_partage_de_l_ecran`, sur un Mac.
- **Où** : `son_mac.rs`
