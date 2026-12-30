# Une règle du vocal ne s'applique pas au salon cinéma

- **Symptôme** : Une fonction marche dans un salon vocal, pas dans un salon cinéma.
- **Cause** : Le code testait `kind == 'voice'` seul.
- **À faire** : `servers::est_vocal` côté serveur, `isVoiceKind` côté front, `servers::TYPES_VOCAUX` en SQL.
