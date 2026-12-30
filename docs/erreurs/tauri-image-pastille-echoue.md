# App Windows : la pastille de notification n'apparaît pas

- **Symptôme** : `Image.fromBytes` échoue.
- **Cause** : La feature Cargo `image-png` de Tauri n'est pas activée.
- **À faire** : `Image.new` avec les pixels RGBA.
- **Où** : PR 759
