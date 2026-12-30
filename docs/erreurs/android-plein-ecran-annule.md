# Android : le plein écran se referme aussitôt

- **Symptôme** : Une vidéo passée en plein écran dans l'app Android revient tout de suite à sa taille.
- **Cause** : Le `WebChromeClient` de wry annule `onShowCustomView`, et wry l'installe après `onWebViewCreate`.
- **À faire** : Envelopper ce client au tour suivant de la boucle principale et lui déléguer toutes ses méthodes. À chaque montée de wry, vérifier que la liste des méthodes déléguées est complète.
- **Où** : `Fullscreen.kt` (`FullscreenChrome`)
