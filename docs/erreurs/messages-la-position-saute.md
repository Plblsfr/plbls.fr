# Messagerie : le texte lu saute quand l'historique se charge

- **Symptôme** : La conversation bouge en remontant.
- **Cause** : La hauteur des lignes non dessinées était dans un `padding`, qui empêche le navigateur de tenir la position.
- **À faire** : Mettre cette hauteur dans des cales (`.cale`, `overflow-anchor: none`). Prendre le repère à l'arrivée de la page, pas au départ de la requête.
- **Contrôle** : `npm run e2e:defilement --workspace web/estompe`
