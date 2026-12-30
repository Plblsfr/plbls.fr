# Lecteur : deux pistes de sous-titres affichées

- **Symptôme** : Une piste non choisie s'ajoute à la bonne.
- **Cause** : Après l'ajout d'un `<track>`, le navigateur choisit lui-même parmi les pistes dont le mode n'a pas changé. Remettre `disabled` sur une piste déjà `disabled` ne compte pas.
- **À faire** : Réappliquer le choix à chaque évènement `change` de `video.textTracks`.
- **Où** : `providers.ts` (`showSubtitle`)
