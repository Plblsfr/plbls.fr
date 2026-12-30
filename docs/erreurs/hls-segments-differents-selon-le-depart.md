# Entracte : segments incompatibles entre spectateurs

- **Symptôme** : Saut ou image abîmée quand un segment gardé ou partagé est réutilisé.
- **Cause** : Un réencodage lancé à un autre endroit produisait d'autres segments.
- **À faire** : Grille fixe de 4 s, `-copyts`, `-output_ts_offset` constant, aucune image clé hors grille. `-force_key_frames` compte depuis `-ss`, pas depuis le début du titre.
- **Contrôle** : `ffprobe -show_entries packet=pts_time`, pas la liste HLS
- **Où** : [`docs/entracte/transcodage.md`](../entracte/transcodage.md)
