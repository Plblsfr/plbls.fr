# Un menu ouvert dans une fenêtre est coupé

- **Symptôme** : Le menu passe dessous ou est tronqué.
- **Cause** : Un parent masque ce qui dépasse, ou les `z-index` se concurrencent.
- **À faire** : Réutiliser `ContextMenu` et `Modal`. Ne pas régler l'ordre par un `z-index` arbitraire.
