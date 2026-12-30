# Virage : la carte reste dézoomée au début du guidage

- **Symptôme** : La carte est au bon endroit, mais au zoom de la France, et n'en bouge plus.
- **Cause** : Deux `recentrer()` de suite. MapLibre signale l'annulation de la première transition après le départ de la seconde, et la flèche coupe alors celle-ci avant la fin du zoom.
- **À faire** : Passer par `recentrer()`, qui repart si sa transition est annulée alors que la carte suit toujours.
- **Contrôle** : `CadenceTest.deuxRecentragesDAffileeGardentLeZoomDuGuidage`, joué à la livraison.
- **Où** : `Carte.kt`
