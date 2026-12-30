# iPhone : la page zoome quand on touche un champ

- **Symptôme** : L'écran zoome à la saisie et ne revient pas.
- **Cause** : IOS zoome sur tout champ de moins de 16 px.
- **À faire** : Garder la règle `@media (pointer: coarse)` à 16 px. Jamais de `maximum-scale` ni de `user-scalable`.
- **Où** : `app.css`
