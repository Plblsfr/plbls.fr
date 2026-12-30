# Playwright : la vidéo de test ne se lit pas

- **Symptôme** : La vidéo reste noire dans les tests.
- **Cause** : Le Chromium de Playwright ne lit ni H.264 ni AAC.
- **À faire** : Utiliser un fichier VP9 et des pistes WAV.
