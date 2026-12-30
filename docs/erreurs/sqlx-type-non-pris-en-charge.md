# SQLx : colonne `numeric` ou `time` illisible

- **Symptôme** : Erreur de type à la compilation ou à la lecture dans Escale.
- **Cause** : Les features `decimal`, `chrono` et `uuid` ne sont pas activées pour tout le workspace.
- **À faire** : Argent en centimes (`integer`), heures en minutes (`smallint`), uuid lus en `id::text` et liés en `$1::uuid`.
