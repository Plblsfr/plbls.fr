# E2E : le bouton « Répondre » n'apparaît jamais

- **Symptôme** : `confort.spec.ts` échoue de temps en temps, délai dépassé sur « Répondre ».
- **Cause** : Le test survole le message en cours d'envoi, remplacé aussitôt par le message confirmé, qui n'a pas reçu le survol.
- **À faire** : Viser `.msg:not(.envoi)` avant de survoler.
- **Où** : PR 973
