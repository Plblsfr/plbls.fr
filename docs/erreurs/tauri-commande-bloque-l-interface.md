# App : l'interface se fige pendant une commande

- **Symptôme** : La fenêtre ne répond plus pendant une lecture de disque ou de matériel.
- **Cause** : Une commande Tauri synchrone tourne sur le fil principal.
- **À faire** : `#[tauri::command(async)]`.
