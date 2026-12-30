# Livraison : le site sert le build Windows

- **Symptôme** : Le site publié contient le front de l'app Windows (`app-v0.84.3`).
- **Cause** : `tauri build` écrasait le `dist` du web, et la clé du cache de l'installeur ne tenait pas compte du workflow : le front web n'était pas reconstruit.
- **À faire** : Avant une livraison, contrôler toute la chaîne (workflows, Dockerfile, caches, contenu produit), pas seulement les tests. Un tag ne se rejoue pas.
- **Où** : `.github/workflows/livraison.yml`
