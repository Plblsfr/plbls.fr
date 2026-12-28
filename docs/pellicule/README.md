# Pellicule

Photos et vidéos de plbls.fr. Le téléphone Android sauvegarde sa pellicule, Windows et le web importent à la main. Les originaux sont
gardés intacts (HEIC, RAW, vidéos) ; le serveur fait les miniatures, les aperçus et une copie lisible des vidéos. Chaque compte a sa
photothèque privée, avec favoris, archive, corbeille de 30 jours et albums partagés avec d'autres comptes.

| Où | Quoi |
|---|---|
| [`api/pellicule`](../../api/pellicule/README.md) | API Rust (axum, sqlx), membre du workspace Cargo, base `pellicule` de PostgreSQL |
| [`openapi.yaml`](openapi.yaml) | routes, vérifiées par un test : chaque route du code y figure, et rien d'autre |
| [`deploy/pellicule/.env.example`](../../deploy/pellicule/.env.example) | secrets du service `pellicule-api` de [`deploy/pellicule/docker-compose.pellicule-api.yml`](../../deploy/pellicule/docker-compose.pellicule-api.yml) |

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
4. Des tâches de fond traitent les médias en parallèle (autant que de cœurs du serveur, de 2 à 4). Chacune réserve un média pour deux heures (`FOR UPDATE SKIP LOCKED`), ce qui empêche deux tâches de prendre le même :
   - métadonnées par exiftool : date de prise (avec le fuseau si l'appareil l'a noté, sinon la date donnée par le téléphone), lieu,
     appareil, dimensions, durée ;
   - miniature (256 px sur le petit côté) et aperçu (2048 px sur le grand côté) en WebP, par ffmpeg. Les HEIC et AVIF passent par
     `heif-convert`, les RAW par l'aperçu JPEG qu'ils contiennent ;
   - pour une vidéo qui n'est pas déjà en MP4 H.264/AAC : une copie MP4 H.264/AAC, 1080 px sur le petit côté au plus ;
   - tout est chiffré puis déposé dans le stockage S3. En cas d'échec (stockage injoignable), le média est réessayé plus tard,
     jusqu'à toutes les 6 heures.

Un format que ffmpeg ne lit pas reste sauvegardé et téléchargeable, sans miniature.

Retouche : l'éditeur (`web/estompe/src/sections/pellicule/editeur/`) calcule le résultat sur l'appareil et envoie ses réglages avec une image.
Le serveur garde les réglages (`medias.retouche`) et chiffre le rendu à côté de l'original (`m/<média>/r-<version>`, miniature `s-<version>`).
Une nouvelle version remplace l'ancienne ; `PATCH` avec `edits: null` efface le rendu et la photo d'origine réapparaît.

`GET /processing` donne les médias du compte encore en traitement, la file de tout le service et une estimation du temps restant, tirée du débit des 60 derniers traitements. L'interface l'affiche et rafraîchit les tuiles qui deviennent prêtes.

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
avec un compte qui a accès à Pellicule (désigné par son `sub`, ou par son adresse e-mail exacte), en lecture (`read`) ou en ajout. Un média mis à la corbeille disparaît des albums ; supprimer un album ne supprime
pas ses médias. Chacun ne modifie que ses propres médias.

## Recherche, frise, carte et souvenirs

- `GET /media?q=` : mots libres cherchés dans le nom du fichier, l'appareil, la commune et le pays, les étiquettes (mot entier, singulier ou pluriel, score d'au moins 0,15) et le début du nom des personnes (sans accents), plus les années (`2023`), les mois (`juillet`) et le jour qui accompagne un mois (`15 août`, sans les noms de fichiers) reconnus dans la requête. `person=<id>[,<id>…]` limite aux photos où toutes ces personnes apparaissent (10 au plus), `faces=solo` aux photos d'un seul visage, `faces=group` à celles de plusieurs, `zone=<lat min>,<lon min>,<lat max>,<lon max>` à un rectangle de la carte.
- `GET /timeline` : nombre d'éléments par mois (heure de Paris), pour la frise des années.
- `GET /places` : photos localisées, pour la carte (fond Plan IGN, points regroupés).
- Lieu d'une photo : la commune la plus proche, écrite à la préparation (et complétée au démarrage pour les photos déjà là) d'après
  `api/pellicule/villes.tsv` et `pays.tsv`, gardés dans le service : aucune position n'est envoyée ailleurs. Source GeoNames (CC BY 4.0),
  régénérée par `node scripts/pellicule/villes.mjs <paquet all-the-cities@3.1.0 installé>`.
- `GET /memories` : photos prises le même jour les années précédentes (« Ce jour-là »).

## Analyse sur l'appareil

Les étiquettes et les visages sont calculés par les apps Windows et Android (crate `apps/estompe/crates/core`, module `vision`), jamais par le serveur ni par un service d'IA :

- modèles ONNX téléchargés une fois à l'activation (environ 390 Mo, empreinte SHA-256 vérifiée), exécutés par `tract` : CLIP ViT-B/32 (image) pour les étiquettes, YuNet pour détecter les visages, SFace pour leur empreinte ;
- les étiquettes sont une liste fixe de 145 mots français (`vision/etiquettes.txt`) dont les vecteurs texte CLIP sont précalculés (`vision/etiquettes.bin`, int8) : aucun modèle de texte sur l'appareil ;
- l'app prend les éléments à analyser (`GET /analysis/pending`), lit leur aperçu et dépose le résultat (`PUT /media/{id}/analysis`). Le serveur range chaque visage dans la personne la plus proche (cosinus ≥ 0,42) ou en crée une ;
- `GET /people` liste les personnes nommées ou vues sur au moins deux éléments ; `PATCH /people/{id}` les nomme ou les ignore (`hidden`, retirées de la liste mais gardées pour la reconnaissance ; `GET /people?hidden=true` les liste), `POST /people/{id}/merge` en fusionne deux (l'interface réunit ainsi plusieurs personnes cochées).

Le navigateur n'analyse rien : il affiche les résultats.

## Vidéo dans les apps

Les apps s'authentifient par jeton, que le lecteur vidéo ne peut pas envoyer. `POST /media/{id}/stream` rend un billet signé (HMAC, lié au média, six heures) et le lecteur lit `GET /media/{id}/stream?t=…` en flux, avec `Range`.
