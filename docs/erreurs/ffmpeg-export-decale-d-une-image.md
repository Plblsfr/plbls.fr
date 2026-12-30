# Clips : l'export est décalé d'une image

- **Symptôme** : La coupe tombe une image trop tôt ou trop tard.
- **Cause** : Une coupe en secondes dépend des arrondis.
- **À faire** : Couper en images : `fps`, puis `trim=start_frame/end_frame`.
