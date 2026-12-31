# Un dossier du NAS rangé sur le disque du serveur

- **Symptôme** : Tanière range les séries sur « / », avec plus de place prise que le disque n'en a.
- **Cause** : le `/diskspace` de Sonarr n'annonçait pas le montage réseau, le dossier retombait sur « / ».
- **À faire** : comparer avec la place libre du dossier racine (`/rootfolder`) avant de choisir un disque.
- **Contrôle** : `un_montage_reseau_non_annonce_ne_tombe_pas_sur_la_racine`
- **Où** : `api/regie/src/disques.rs`
