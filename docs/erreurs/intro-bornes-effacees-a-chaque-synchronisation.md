# Entracte : les intros détectées disparaissent

- **Symptôme** : Chaque synchronisation relance la détection.
- **Cause** : La date du fichier, plus précise que la microseconde de PostgreSQL, semblait toujours différente.
- **À faire** : Comparer les dates à la microseconde.
