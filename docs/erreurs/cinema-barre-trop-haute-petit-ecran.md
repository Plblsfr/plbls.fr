# Mode cinéma : la barre du lecteur couvre un petit écran

- **Symptôme** : Sous 720 px de large ou 520 px de haut, les commandes occupent toute la hauteur.
- **Cause** : Les réglages passaient à la ligne, et la place des messages venait d'une hauteur supposée.
- **À faire** : Faire défiler `.lecteur-options` sur une ligne. Placer messages et sous-titres d'après la hauteur mesurée (`--lecteur-barre`, `--lecteur-bas`). Une grille de `.stage` posée dans une requête média vaut aussi en mode cinéma : la remettre à une ligne.
- **Contrôle** : `npm run e2e:cinema --workspace web/estompe`
