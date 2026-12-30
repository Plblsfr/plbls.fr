# App Windows : un objet Media Foundation refuse de changer de fil

- **Symptôme** : La compilation échoue, l'objet n'est pas `Send`.
- **Cause** : `let Envoi(x) = …` dans une fermeture ne capture que le champ.
- **À faire** : Le passer dans `Envoi` et le reprendre par `prendre()`.
- **Où** : `replay/win/`
