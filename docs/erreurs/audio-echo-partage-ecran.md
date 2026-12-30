# Partage d'écran : une personne s'entend dans le son partagé

- **Symptôme** : B regarde le partage de A avec le son et entend sa propre voix.
- **Cause** : La capture du navigateur prend tout le son de l'ordinateur, voix de l'appel comprises.
- **À faire** : Demander `restrictOwnAudio` dans `getDisplayMedia`. Linux l'ignore.
- **Où** : `voice.svelte.ts`, PR 920
