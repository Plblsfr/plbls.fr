# Vocal : écho en haut-parleur quand une sortie audio est choisie

- **Symptôme** : Les autres s'entendent en écho chez une personne en haut-parleur.
- **Cause** : LiveKit (`webAudioMix`) n'applique pas la sortie choisie à l'arrivée dans le salon. Le son part sur la sortie par défaut, l'anti-écho surveille l'autre.
- **À faire** : Appeler `switchActiveDevice` juste après `room.connect`.
- **Où** : `voice.svelte.ts`, PR 885
