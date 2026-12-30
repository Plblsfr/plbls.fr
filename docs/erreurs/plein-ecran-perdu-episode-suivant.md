# Plein écran perdu en changeant d'épisode

- **Symptôme** : « Épisode suivant » quitte le plein écran.
- **Cause** : `router.go` ferme tout ce qui est inscrit auprès de Retour, plein écran compris.
- **À faire** : `router.go(href, { fermer: false })` pour l'épisode suivant.
- **Où** : PR 892
