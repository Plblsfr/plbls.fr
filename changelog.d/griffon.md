- [x] Griffon, prise de notes. Nouveau service `api/griffon` (permission aegis `griffon:access`), avec :
  - des notes en Markdown étendu (tâches avec échéance, encadrés repliables, inclusions de notes, images et PDF joints, aperçus de liens) ;
  - des dossiers imbriqués, des tags et des liens `[[note]]` avec rétroliens, et la recherche plein texte ;
  - le partage en lecture ou en écriture par adresse e-mail, une corbeille de 30 jours et la synchronisation avec copie de conflit ;
  - des fichiers joints chiffrés au repos (AES-256-GCM).

  Nouvelle section Griffon dans Estompe (web, Android, Windows) : éditeur par blocs sur le Markdown, lecture et écriture hors ligne.
  La dictée utilise le moteur de l'appareil (Android : reconnaissance embarquée ; Windows : SAPI). Câblage : CI, image, compose, version
  et Quai.

  Non fait :
  - pas de dictée sur le web ni d'historique des versions ;
  - le contenu des notes n'est pas chiffré dans PostgreSQL (la recherche plein texte se fait dans la base) : il dépend du chiffrement du disque.

  Non vérifié :
  - le rendu visuel ;
  - la compilation Kotlin et la dictée sur un vrai appareil Android ;
  - la dictée SAPI sur un vrai Windows (seulement `cargo check` et `clippy` en croisé) ;
  - le build Tauri Windows et Android ;
  - la construction de l'image Docker ;
  - le déploiement Dokploy.
