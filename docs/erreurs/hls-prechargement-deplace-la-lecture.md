# Entracte : lecture et préchargement se gênent

- **Symptôme** : La lecture attend dès que le préchargement est actif.
- **Cause** : Une demande de préchargement déplaçait le transcodage en cours.
- **À faire** : Une requête `?avance=1` ne déplace jamais un transcodage.
