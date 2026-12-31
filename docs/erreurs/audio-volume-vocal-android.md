# Vocal Android : les touches de volume ne changent pas le son

- **Symptôme** : En vocal sans casque, le volume baisse ou monte à l'écran mais pas dans le haut-parleur.
- **Cause** : La WebView ouvre la sortie des voix avant le micro, donc en flux « média ». Pendant un appel, Android règle le flux « appel ». Cause lue dans le code de Chromium et d'Android, pas mesurée sur un téléphone.
- **À faire** : Régler aussi le flux « média » pendant le vocal (`reglerVolume`). La WebView remet le haut-parleur à chaque ouverture du micro : réappliquer la sortie choisie (`route`).
- **Où** : `VoiceService.kt`, `MainActivity.kt`
