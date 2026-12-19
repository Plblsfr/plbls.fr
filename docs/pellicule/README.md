# Pellicule

Photos et vidéos de plbls.fr. Le téléphone Android sauvegarde sa pellicule, Windows et le web importent à la main. Les originaux sont
gardés intacts (HEIC, RAW, vidéos) ; le serveur fait les miniatures, les aperçus et une copie lisible des vidéos. Chaque compte a sa
photothèque privée, avec favoris, archive, corbeille de 30 jours et albums partagés par adresse e-mail.

| Où | Quoi |
|---|---|
| [`api/pellicule`](../../api/pellicule/README.md) | API Rust (axum, sqlx), membre du workspace Cargo, base `pellicule` de PostgreSQL |
| [`openapi.yaml`](openapi.yaml) | routes, vérifiées par un test : chaque route du code y figure, et rien d'autre |
| [`deploy/pellicule/.env.example`](../../deploy/pellicule/.env.example) | secrets du service `pellicule-api` de [`deploy/docker-compose.yml`](../../deploy/docker-compose.yml) |

## Permission

Pellicule se déclare à aegis par un manifeste (application `pellicule`, renvoyé toutes les 10 minutes). Sa permission est fermée par défaut :

| Permission | Ouvre |
|---|---|
| `pellicule:access` | toute Pellicule : sa photothèque, ses albums, ceux qu'on lui partage, la corbeille |

Chaque route relève de cette permission ou d'une exception motivée : la santé et `GET /me`. La table des routes l'impose
(`api/pellicule/src/routes.rs`). Si aegis est injoignable, les routes soumises à la permission répondent 503 `aegis_unavailable` ;
sans `AEGIS_TOKEN_PELLICULE`, tout est refusé.

## Envoi et traitement

1. L'app calcule le SHA-256 du fichier et l'annonce (`POST /uploads`). Un fichier déjà présent dans la photothèque n'est pas renvoyé.
2. Le contenu part par morceaux de 16 Mio au plus. Un envoi coupé reprend à la position que le serveur donne. Les morceaux attendent
   dans le volume `pellicule-envois` ; un envoi abandonné est effacé au bout de 7 jours.
3. `POST /uploads/{id}/complete` vérifie l'empreinte et crée le média, en traitement.
4. Une tâche de fond traite les médias un par un :
   - métadonnées par exiftool : date de prise (avec le fuseau si l'appareil l'a noté, sinon la date donnée par le téléphone), lieu,
     appareil, dimensions, durée ;
   - miniature (256 px sur le petit côté) et aperçu (2048 px sur le grand côté) en WebP, par ffmpeg. Les HEIC et AVIF passent par
     `heif-convert`, les RAW par l'aperçu JPEG qu'ils contiennent ;
   - pour une vidéo qui n'est pas déjà en MP4 H.264/AAC : une copie MP4 H.264/AAC, 1080 px sur le petit côté au plus ;
   - tout est chiffré puis déposé dans le stockage S3. En cas d'échec (stockage injoignable), le média est réessayé plus tard,
     jusqu'à toutes les 6 heures.

Un format que ffmpeg ne lit pas reste sauvegardé et téléchargeable, sans miniature.

## Stockage et chiffrement

- Stockage compatible S3 uniquement (OVHcloud Object Storage), adressé en chemin (`<endpoint>/<bucket>/m/<média>/<o|t|p|v>`), requêtes
  signées en AWS Signature V4. Rien ne passe par un tiers ni par une URL présignée : l'API sert chaque fichier.
- Chaque objet est chiffré par blocs de 1 Mio en AES-256-GCM. La clé de l'objet est dérivée de `PELLICULE_CHIFFREMENT_CLE` (32 octets
  en base64, dans Vault), d'un sel tiré à chaque traitement et du nom de l'objet ; le numéro du bloc fait le nonce et le dernier bloc
  est marqué, si bien qu'un objet tronqué, déplacé ou réordonné ne s'ouvre pas. Les blocs permettent de lire une plage (`Range`) sans
  tout télécharger : une vidéo se lit et s'avance dans le navigateur.
- Si la clé est perdue, les photos sont perdues : en garder une copie hors de Vault.
- Les métadonnées (dates, lieux, noms de fichiers) sont en clair dans PostgreSQL.

## Téléphone et suppressions

Chaque média garde l'appareil et l'identifiant local qui l'ont envoyé. Supprimer une photo sur le téléphone la met à la corbeille du
serveur, avec trois garde-fous :
1. seul l'appareil qui a envoyé une photo peut la supprimer ainsi ;
2. elle passe par la corbeille (30 jours, `PELLICULE_CORBEILLE_JOURS`) ;
3. au-delà de 50 photos d'un coup, la personne doit confirmer (`409 confirmation_required`).

Dans l'autre sens, `GET /sync?since=<révision>` donne ce qui a changé sur le serveur, corbeille comprise, pour que le téléphone supprime
à son tour. Restaurer une photo de la corbeille ne la remet pas sur le téléphone.

## Albums

Un album rassemble des médias de son propriétaire et, s'il le partage en ajout (`add`), ceux des personnes invitées. Le partage se fait
par adresse e-mail, en lecture (`read`) ou en ajout. Un média mis à la corbeille disparaît des albums ; supprimer un album ne supprime
pas ses médias. Chacun ne modifie que ses propres médias.
