# Clips : l'export reste affiché « en cours »

- **Symptôme** : L'export est fini mais l'interface l'attend encore.
- **Cause** : L'évènement de fin peut arriver avant le retour de la commande qui l'a lancé.
- **À faire** : Suivre un export seulement par ses évènements.
