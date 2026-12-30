# Cargo : monter une dépendance relance tous les services

- **Symptôme** : Une petite montée de version casse ou relance la CI d'un service sans rapport.
- **Cause** : Les versions sont communes, dans `[workspace.dependencies]`.
- **À faire** : Tester tout le workspace après un changement de `Cargo.toml` ou `Cargo.lock` à la racine.
