- [x] Ménage : code et services inutilisés. Retire l'overlay natif d'essai de l'app Windows, le CDN de plbls-ui, les scripts de tags manuels et des dépendances inutiles, et la commande d'import de l'historique d'Estompe vers Entracte, jamais utilisée. Le moteur du flou de caméra vient de npm. Non vérifié : flou de caméra dans les vraies apps Windows et Android.

## Note
Rien

## Déploiement
- Après : supprimer dans Coolify la ressource `cdn`, son volume `cdn-data` et son domaine, si elle existe
