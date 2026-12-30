# Clips : l'export avec du texte est refusé

- **Symptôme** : L'export s'arrête sur une différence de dimensions.
- **Cause** : La webview dessine le texte et l'export l'incruste. Les deux calculent la taille de sortie.
- **À faire** : Modifier ensemble `dimensionsSortie` (TypeScript) et `dimensions_sortie` (Rust). Une sortie au rapport imposé se calcule en multiples pairs.
