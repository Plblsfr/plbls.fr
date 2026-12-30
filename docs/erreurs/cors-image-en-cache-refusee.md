# CORS : une image déjà affichée est refusée par `fetch`

- **Symptôme** : L'aperçu s'affiche, mais l'éditeur de Pellicule ne peut pas le relire. Requête en échec, sans réponse.
- **Cause** : L'image, chargée par `<img>` sans `Origin`, est mise en cache sans en-tête CORS. `fetch` reçoit cette copie.
- **À faire** : `Vary: Origin` sur toute réponse qui dépend de l'origine, et `cache: 'reload'` pour une lecture par script.
- **Où** : `api/pellicule`, PR 756
