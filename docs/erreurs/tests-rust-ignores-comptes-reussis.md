# Tests Rust verts sans avoir touché la base

- **Symptôme** : Tout passe en local, la CI échoue.
- **Cause** : Sans `TEST_DATABASE_URL`, un test affiche « ignoré : Docker indisponible » et compte comme réussi.
- **À faire** : Définir `TEST_DATABASE_URL` avec un compte superutilisateur.
