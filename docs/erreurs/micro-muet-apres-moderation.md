# Vocal : micro muet après avoir été rendu par un modérateur

- **Symptôme** : Il faut quitter le salon et revenir pour parler.
- **Cause** : Retirer le droit fait dépublier la piste par LiveKit. L'app ne la republiait pas.
- **À faire** : Republier le micro sur `ParticipantPermissionsChanged`.
- **Où** : `voice.svelte.ts`, PR 889
