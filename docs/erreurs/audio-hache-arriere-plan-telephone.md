# Vocal : son haché sur téléphone verrouillé ou en arrière-plan

- **Symptôme** : Téléphone verrouillé ou app en arrière-plan, on entend mal les autres et ils nous entendent mal.
- **Cause** : DeepFilterNet3 tourne sur le fil audio du contexte partagé par LiveKit (`webAudioMix`), qui joue aussi les voix reçues. En arrière-plan, Android ralentit l'app : le calcul prend du retard et troue le son dans les deux sens.
- **À faire** : Suspendre DeepFilterNet3 (`setEconomie`) quand la page est cachée sur téléphone. La réduction de bruit du navigateur reste active. Ne rien ajouter de lourd sur ce fil audio.
- **Où** : `micprocessor.ts`, `voice.svelte.ts`
