# Vocal : la réduction de bruit « Renforcée » ne se charge pas

- **Symptôme** : RNNoise remplace DeepFilterNet3. Le journal de débogage le dit (`vocal`).
- **Cause** : Le modèle exige un `AudioContext` à 48 kHz, et un `TextDecoder`, absent d'un AudioWorklet.
- **À faire** : Garder le `TextDecoder` minimal de `deepfilter.worklet.ts` et la fréquence de 48 kHz. Charger le WASM depuis le site, jamais depuis un CDN, et ne pas le précacher : il pèse 34 Mo.
- **Où** : `web/apps/estompe/lib/micprocessor.ts`
