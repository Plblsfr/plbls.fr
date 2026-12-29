- [x] Retrait de Griffon. Le service de notes disparaît du dépôt : API, section de l'app, compose, variables et docs. aegis marque sa permission comme ancienne. La base et les fichiers de production ne sont pas touchés. Non fait : effacer les notes, retirer ce qui reste dans Coolify et Vault. Non vérifié : builds Windows, Mac et Android, aegis sur la base de production.

## Note
- Amélioration : Griffon : le service de notes est arrêté et n'apparaît plus dans Plbls

## Déploiement
- Avant : garder le volume `griffon-fichiers` quand vous supprimez la ressource `griffon-api`, sinon les fichiers joints sont perdus
- Avant : garder `GRIFFON_CHIFFREMENT_CLE` dans Vault tant que ces fichiers existent, elle seule les déchiffre
- Après : dans Tanière, Droits, choisir « Effacer » sous les anciennes permissions pour retirer celle de Griffon
