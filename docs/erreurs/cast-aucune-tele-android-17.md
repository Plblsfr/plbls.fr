# App Android : aucune télé trouvée depuis Android 17

- **Symptôme** : « Diffuser » ouvre une liste vide, alors que la télé est sur le même Wi-Fi.
- **Cause** : Une app qui vise le SDK 37 n'a plus accès au réseau local sans `ACCESS_LOCAL_NETWORK`, à demander à l'exécution. Rien n'échoue : la liste reste vide.
- **À faire** : Demander la permission avant d'ouvrir le choix de l'appareil. Sous GrapheneOS, les services Google Play ont besoin eux aussi de « Appareils à proximité ».
- **Où** : `Diffusion.kt`, `AndroidManifest.xml`
