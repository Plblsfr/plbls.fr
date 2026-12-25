# Instant replay (app Windows)

L'app Windows garde en mémoire les dernières secondes ou minutes d'un jeu et les enregistre en clip MP4 sur un raccourci clavier (issue #158).
La fonction est désactivée par défaut et n'existe que sous Windows. Aucun changement côté serveur.

Ce document décrit le moteur natif (Rust) et son contrat avec le front. Tout ce qui touche le matériel (carte graphique, Windows Graphics Capture,
Media Foundation, WASAPI) est **non vérifié** : le code compile pour Windows mais n'a jamais tourné sur un appareil. Voir « Vérification ».

## Build

Feature cargo `instant-replay` de `apps/estompe/windows/src-tauri`. Elle compile pour `x86_64-pc-windows-gnu` (mingw, build par défaut) et pour MSVC,
seule ou avec `livekit-native` et `overlay-natif`. Les scripts `release-windows.sh` et `build-test-windows.sh` l'activent ; `INSTANT_REPLAY=0` la retire.

```sh
cd apps/estompe/windows && PATH=../../../node_modules/.bin:$PATH tauri build -- --features instant-replay
```

Sans la feature, les commandes `replay_*` existent et renvoient l'erreur « instant replay absent de ce build » ; `replay_disponible` répond
`disponible: false`. Avec la feature hors Windows (tests), seule la galerie fonctionne.

Dépendances ajoutées par la feature : `windows` 0.62 (déjà dans l'arbre par `wasapi` et `xcap`, features au plus juste), `wasapi` 0.24 (partagé avec
`livekit-native`), `nnnoiseless` 0.5 (RNNoise en Rust pur, licence BSD-3-Clause, sans ses dépendances de binaire).

## Chaîne de traitement

Aucune image ne passe par le processeur. Fichiers dans `apps/estompe/windows/src-tauri/src/replay/` (`win/` : code Windows seulement).

1. **Détection** (`jeux/`, `win/mod.rs`) : un crochet `SetWinEventHook` (premier plan, réduction, déplacement de la fenêtre au premier plan) prévient le moteur,
   qui classe la fenêtre avec `jeux::cible` : liste des jeux connus, plein écran sans bordure, jeux ajoutés (chemin de l'exécutable), jeux exclus
   (nom de l'exécutable ou nom du jeu). Le crochet n'existe que si la fonction est activée. La fermeture du jeu est vue par une attente sur son processus.
2. **Capture** (`win/capture.rs`) : Windows Graphics Capture de la **fenêtre** du jeu, en texture D3D11, sur un appareil D3D11 propre au moteur. Rien d'autre
   n'est capturé : ni le bureau, ni l'overlay d'Estompe, ni une fenêtre posée par-dessus. Curseur selon le réglage, bordure jaune retirée quand Windows le permet.
3. **Conversion** (`win/gpu.rs`) : mise à l'échelle et BGRA vers NV12 (BT.709, 16-235) par le Video Processor D3D11. Écran en HDR : capture en 16 bits flottants,
   puis un nuanceur ramène l'image en SDR (blanc SDR de l'écran lu par `DisplayConfigGetDeviceInfo`, compression des hautes lumières, gamma sRGB).
4. **Encodage** : débit constant, une image clé par seconde, sans images B. **Aucun repli logiciel** : sans encodeur matériel, la fonction est indisponible.
   - `win/amf.rs` : sur une carte AMD, AMF appelé directement (`amfrt64.dll` du pilote, méthodes appelées par leur rang dans les tables des en-têtes du SDK AMF 1.5).
     C'est le premier essai : le MFT d'AMD (`AMDh264Encoder`) prend une image puis n'encode rien, quelle que soit sa configuration (vu sur Radeon RX 7800).
     **Essai hors de l'app** (`amf::essai_hors_processus`, modèle des `obs-amf-test` d'OBS) : AMF est appelé sans filet, une erreur à cet endroit ferme le
     programme. Au démarrage du moteur, l'app relance donc son propre exécutable avec `--essai-amf <LUID de la carte>` (traité en tête de `run()`, avant Tauri et
     l'instance unique) : ce second processus ouvre AMF de 7680x4320 à 1280x720 pour chaque codec, encode une image en 1280x720, écrit une ligne `amf <codec>
     <largeur> <hauteur>` par codec réussi puis `amf fin`, et quitte. S'il plante, ne répond pas en 20 s ou n'écrit pas `amf fin`, AMF n'est pas utilisé pendant
     ce lancement et l'encodeur Media Foundation est pris. Un codec sans ligne ne passe jamais par AMF. Les résolutions maximales annoncées dans les réglages
     viennent de cet essai ; le plafond de macroblocs par seconde est celui du niveau 5.2 (H.264) ou 6.2 (HEVC), AMF ne l'annonçant pas par ce chemin.
     **Garde-fou dans l'app** (`garde.rs`) : seconde protection, pour une session ouverte dans l'app après un essai réussi. À l'ouverture d'une session AMF tant
     qu'aucune image n'a été encodée, le fichier `estompe-amf.txt` du dossier des journaux reçoit `essai <version>` ; il passe à `libre` si la session se termine
     sans image, à `valide` à la première image encodée. Au lancement, `essai` pour la version en cours signifie que l'app s'est arrêtée pendant une telle session :
     AMF n'est plus essayé ni appelé, et le front reçoit `replay://erreur` `amf-desactive`, jusqu'à la version suivante. Un arrêt après la première image
     encodée n'est pas couvert.
   - `win/encodeur.rs` : sinon, MFT matériel Media Foundation (NVENC, QuickSync), choisi dès qu'AMF ne s'ouvre pas (bibliothèque absente, carte d'une autre marque).
   **Entrée de l'encodeur** (`cadence::Entree`) : après AMF (huit textures individuelles), le MFT reçoit les images de trois façons, essayées dans l'ordre. Si l'encodeur a accepté une image et n'en a encodé
   aucune au bout de 2 secondes (code interne `encodeur-muet`), la session redémarre avec la suivante, gardée ensuite pour les sessions de ce lancement de l'app :
   textures de la réserve Media Foundation (`IMFVideoSampleAllocatorEx`), puis huit textures individuelles réutilisées à tour de rôle, puis mémoire vive (l'image
   convertie est relue de la carte graphique et l'encodeur ne reçoit plus le gestionnaire D3D ; seul cas où une image passe par le processeur). Les trois échouent :
   arrêt, code `gpu-sature`. La ligne « tampon armé » des journaux donne l'entrée en cours.
5. **Cadence** (`cadence.rs`, `win/mod.rs`) : un minuteur haute résolution émet une image à chaque échéance. Sans nouvelle image du jeu, la dernière est
   répétée ; au-delà de 3 images de retard, les suivantes sont comptées perdues. Chaque image garde son horodatage réel : durée et synchronisation restent justes.
6. **Son** (`win/son.rs`, `son_wasapi.rs`) : WASAPI « process loopback » sur le processus du jeu et ses enfants (piste « Jeu », stéréo), et, si le réglage est
   actif, le micro (piste « Micro », mono) avec RNNoise et le gain. Les silences sont comblés d'après l'horloge commune avec la vidéo. Chaque piste est encodée
   en AAC par le MFT de Windows. Micro éteint : aucun périphérique de capture n'est ouvert.
7. **Tampon** (`tampon.rs`) : seules les unités compressées sont gardées, en RAM. Éviction par groupe d'images entier, plafond en durée et en octets.
8. **Sauvegarde** (`ecriture.rs`, `mp4.rs`) : un instantané du tampon (sans copie des données) part dans une file ; un fil à part, en priorité basse, écrit le MP4
   (`moov` en tête, pistes entrelacées par seconde), puis l'annexe et la vignette. Le tampon continue de tourner.

Le partage d'écran natif (`screen_native.rs`) et le moteur partagent la boucle de capture WASAPI de `son_wasapi.rs`.

### Partage d'écran natif

Avec `livekit-native` et `instant-replay`, le partage d'écran natif passe par la même chaîne (`win/diffusion.rs`, logique testable dans `direct.rs`) :
Windows Graphics Capture de la fenêtre ou de l'écran (curseur compris), conversion NV12 et mise à l'échelle sur la carte graphique, encodeur matériel H.264
(AMF puis Media Foundation, mêmes entrées essayées dans l'ordre, même garde-fou AMF), puis publication des unités déjà encodées
(`VideoEncoderBackend::PreEncoded`, `capture_encoded_frame` de LiveKit). Aucune image ne passe par le processeur. libwebrtc n'ayant aucun encodeur matériel
sous Windows, l'ancienne chaîne (relecture de chaque image, conversion I420 et encodage H.264 logiciel par libwebrtc) n'est plus qu'un repli quand la chaîne
matérielle ne s'ouvre pas ; la notification de démarrage dit laquelle est retenue.

- **Flux temps réel** (`Parametres::temps_reel`) : profil H.264 Constrained Baseline (celui que le SDP de LiveKit annonce), une image clé toutes les
  `GOP_DIRECT_S` secondes, plus celles que LiveKit demande (`take_keyframe_request` : nouveau spectateur, perte), forcées par `Commande`. Le débit cible
  de l'estimation de bande passante (`take_rate_control_request`) est appliqué à l'encodeur, plafonné au débit choisi.
- **Cadence** (`direct::Rythme`) : une image est encodée quand le jeu en fournit une nouvelle, au plus à la cadence choisie, horodatée à sa capture. Un écran
  figé renvoie sa dernière image toutes les 500 ms ; une image clé demandée part à la prochaine échéance même sans image neuve.
- **Taille** (`direct::dimensions`) : celle de la source, ramenée à la hauteur choisie et au côté maximal de l'encodeur, paire. Un changement de taille de la
  source (fenêtre redimensionnée) rouvre la chaîne, avec une image clé. La fermeture de la fenêtre partagée arrête le partage.
- **L'essai AMF hors processus** est fait une fois par lancement de l'app et par carte, pour le moteur comme pour le partage.

### États

| État | Sens |
|---|---|
| `inactif` | fonction désactivée, ou aucun jeu détecté |
| `arme` | le tampon tourne : capture, encodeur et son ouverts |
| `pause` | le jeu n'est plus au premier plan, ou le partage d'écran a la priorité : tout est fermé, **le tampon est gardé**, reprise automatique |
| `indisponible` | pas d'encodeur matériel, ou capture refusée pour ce jeu ; `raison` dit pourquoi |

Le tampon est vidé à la fermeture du jeu, au changement de jeu, à la désactivation, et quand un réglage vidéo ou audio change. Si l'image du jeu change de
taille, la session redémarre et le passé est perdu (évènement `replay://erreur`, code `image-changee`).

Jeu qui refuse la capture : l'état passe à `indisponible` (code `capture-refusee`), sans contournement. Un jeu qui ne livre aucune image en 5 secondes
d'échéances (plein écran exclusif) est traité de même.

### Réglages effectifs

- Résolution : réduction seulement, rapport conservé, dimensions paires (`reglages::dimensions`).
- Cadence : plafonnée par le rafraîchissement de l'écran du jeu (`EnumDisplaySettingsW`) et par l'encodeur (`MF_VIDEO_MAX_MB_PER_SEC` lu sur le MFT ; s'il ne
  l'annonce pas, la limite du niveau 5.2 pour H.264 et 6.2 pour HEVC).
- Codec : H.264 si l'encodeur H.264 accepte la résolution et la cadence, sinon HEVC.
- Débit : table de l'issue (qualité haute), 65 % en moyenne, 40 % en basse ; interpolé selon le nombre de pixels hors des quatre résolutions de la table.
- Durée : le tampon ne dépasse pas un quart de la RAM libre ; `dureeMaxS` le reflète.
- Un réglage hors de portée n'est pas refusé par `replay_configurer` : le moteur applique le plus proche (résolution native, cadence inférieure, durée plafonnée)
  et `replay_etat` donne les valeurs réelles.

### Carte graphique retenue

L'adaptateur est le premier, dans l'ordre « haute performance » de Windows (`EnumAdapterByGpuPreference`), qui possède un encodeur matériel : c'est celui que
Windows attribue aux jeux sur un portable à deux cartes. La capture et l'encodage se font sur cet adaptateur. **Non vérifié** sur un appareil à deux cartes.

## Fichiers

- Dossier des clips : `Vidéos/Plbls` par défaut, ou `Vidéos/Estompe` s'il existe déjà. Rien n'y est créé avant la première sauvegarde.
- Clip : `<Jeu> AAAA-MM-JJ HH-MM-SS.mp4` (heure locale, caractères interdits par Windows retirés, ` (2)` en cas de collision).
  Vidéo H.264 ou HEVC, une piste AAC « Jeu », et une piste AAC « Micro » si le micro est actif.
- Sous-dossier caché `.estompe/` : `<clip>.mp4.json` (jeu, date, durée, codec, dimensions, cadence, pistes audio, `voix`, et `origine` pour un montage exporté),
  `<clip>.mp4.jpg` (vignette, produite par le ffmpeg embarqué), `envoi/` (fichiers réencodés pour l'envoi, purgés à chaque `replay_configurer`), fichiers
  `.part` pendant une écriture, et les fichiers de l'éditeur ([`editeur-clips.md`](editeur-clips.md) : aperçu, pistes audio extraites, projets dans `projets/`). Renommer ou
  supprimer un clip renomme ou supprime tous ses fichiers de `.estompe/`.
  Un MP4 déposé à la main apparaît dans la galerie sans ces informations.
- Quota : somme des clips et de `.estompe/`. Quota déjà atteint : la sauvegarde est refusée (`quota`). Clip qui fait franchir le quota : il est écrit, puis
  `replay://erreur` `quota` prévient. **Aucun clip n'est jamais supprimé par le moteur** : `replay_stockage` propose les plus anciens, le front confirme.
- Le dossier des clips est ajouté au scope du protocole `asset:` à l'exécution (`allow_directory`) ; `tauri.conf.json` garde un scope vide.

## Contrat avec le front

Commandes Tauri. Les objets sont en `camelCase`. Toute commande peut échouer avec un message en français.

| Commande | Arguments | Réponse |
|---|---|---|
| `replay_disponible` | | `{ disponible, raison, encodeur }` |
| `replay_options` | `reglages` | `{ resolutions: [{ id, disponible, raison }], cadences: [{ ips, disponible, raison }], dureeMaxS, raisonDuree, codec, debitKbps, memoireOctets }` |
| `replay_configurer` | `reglages` | rien |
| `replay_etat` | | `{ etat, jeu, raison, codec, largeur, hauteur, ips, microParDefaut }` |
| `replay_sauvegarder` | | rien (le résultat arrive par évènement) |
| `replay_partage` | `actif`, `suspendre` (optionnel) | rien |
| `replay_clips` | | `[{ chemin, nom, jeu, date, dureeS, tailleOctets, vignette, codec, largeur, hauteur, ips, pistesAudio, voix, origine }]`, du plus récent au plus ancien |
| `replay_renommer` | `chemin`, `nom` | nouveau chemin |
| `replay_supprimer` | `chemins` | rien |
| `replay_ouvrir_dossier` | | rien |
| `replay_stockage` | | `{ utiliseOctets, quotaOctets, depasse, plusAnciens }` |
| `replay_vers_h264` | `chemin`, `tailleMaxOctets` (ou `null`) | chemin d'un fichier H.264 + AAC |
| `replay_choisir_executable`, `replay_choisir_dossier` | | chemin, ou `null` si annulé |
| `replay_fenetres` | | `[{ nom, chemin }]`, les programmes qui ont une fenêtre ouverte |

`reglages` (validés côté Rust, une valeur hors bornes fait échouer la commande) :

| Champ | Valeurs | Défaut |
|---|---|---|
| `actif` | booléen | `false` |
| `resolution` | `"720p"`, `"1080p"`, `"1440p"`, `"4k"`, `"native"` | `"1080p"` |
| `ips` | 30, 60, 120, 144 | 60 |
| `dureeS` | 15 à 300 | 30 |
| `qualite` | `"basse"`, `"moyenne"`, `"haute"` | `"haute"` |
| `micro` | booléen | `false` |
| `microLibelle` | libellé du micro choisi dans la webview (`MediaDeviceInfo.label`), `null` pour le micro par défaut | `null` |
| `microReduction` | `"off"`, `"standard"`, `"strong"` (valeurs de `prefs.noise`) ; hors `"off"`, RNNoise est appliqué | `"strong"` |
| `microGain` | multiplicateur de 0 à 3 (`prefs.micGain / 100`) | 1 |
| `curseur` | booléen | `false` |
| `dossier` | chemin absolu, `null` pour le dossier par défaut | `null` |
| `quotaOctets` | 1 Go au moins | 20 Go |
| `jeuxAjoutes` | chemins complets d'exécutables (200 au plus) | `[]` |
| `jeuxExclus` | noms d'exécutables sans dossier, ou noms de jeux (200 au plus) | `[]` |

Précisions :

- `replay_configurer` est à appeler au lancement et à chaque changement de réglage. Il démarre le moteur ; tant qu'il n'a pas été appelé avec `actif: true`,
  ni crochet, ni carte graphique, ni micro ne sont touchés. Changer un réglage vidéo ou audio vide le tampon (au front de prévenir avant).
- `replay_options` et `replay_disponible` lisent le matériel : ils échouent ou répondent `disponible: false` sans encodeur matériel. La source prise pour les
  plafonds est la fenêtre du jeu en cours, sinon l'écran principal.
- `replay_etat` : `etat` vaut `"inactif"`, `"arme"`, `"pause"` ou `"indisponible"` ; `codec`, `largeur`, `hauteur`, `ips` ne sont renseignés que dans l'état `arme`.
  `microParDefaut` est vrai quand `microLibelle` n'a correspondu à aucun périphérique et que le micro par défaut de Windows a été pris.
- `replay_partage(actif, suspendre)` : à appeler au début (`actif: true`) et à la fin (`actif: false`) de tout partage d'écran. Tampon et partage tournent
  ensemble ; si l'encodeur refuse ou perd sa session pendant un partage, le tampon passe en `pause` au lieu d'`indisponible`. `suspendre: true` force la pause
  tout de suite (i/s du partage en chute). `actif: false` relance le tampon.
- Galerie : `chemin` doit désigner un `.mp4` placé directement dans le dossier des clips (chemin canonisé, liens suivis) ; tout autre chemin est refusé.
  `date` est une date ISO locale sans fuseau pour un clip d'Estompe, en UTC avec `Z` pour un fichier sans annexe. Sans annexe : `jeu`, `codec` et `vignette`
  valent `null`, les nombres valent 0. `origine` est le nom du clip source d'un montage exporté, `null` sinon. `voix` dit si le micro est dans
  le fichier ; un clip enregistré avant ce champ est dit avec voix quand il a plus d'une piste audio.
- `replay_vers_h264` : renvoie le clip lui-même s'il est déjà en H.264, à une seule piste audio et sous `tailleMaxOctets`. Sinon produit un fichier dans
  `.estompe/envoi/` (lisible par `asset:`) avec le ffmpeg embarqué : les deux pistes audio sont mélangées en une, la vidéo est copiée si elle convient, ou
  réencodée par un encodeur matériel au débit qui tient dans la taille (`galerie::debit_pour_taille`, hauteur réduite sous 6 Mbit/s). Échoue si le clip est
  trop long pour la taille, ou si le résultat la dépasse encore.
- Le raccourci global (`Alt+F10` par défaut) est enregistré par le front, qui appelle `replay_sauvegarder`. Deux appels rapprochés donnent deux clips.

Évènements :

| Évènement | Charge |
|---|---|
| `replay://etat` | celle de `replay_etat`, à chaque changement |
| `replay://clip` | `{ chemin, nom, jeu, dureeS, tailleOctets }` |
| `replay://erreur` | `{ code, message }` |

Codes d'erreur : `tampon-vide`, `disque-plein`, `dossier-inaccessible`, `quota`, `ecriture` (clip non enregistré, sauf `quota` après un clip écrit) ;
`capture-refusee`, `gpu-sature` (encodeur refusé ou arrêté), `sans-encodeur`, `gpu`, `minuteur`, `tampon` (arrêt du tampon) ; `image-changee` (redémarrage) ;
`son-indisponible`, `micro-indisponible` (la piste manque, le tampon tourne).

Quand plus de 20 % des images sont perdues sur 10 secondes, un avertissement est émis sans arrêt du tampon, avec le code de la cause qui en a perdu le plus
(`cadence::Perte`) : `capture-en-retard` (la boucle de capture a plus de 3 images de retard), `encodeur-sature` (la file de l'encodeur est pleine),
`conversion` (l'allocation ou la conversion de l'image a échoué). Ces codes ne disent pas que la carte graphique est saturée : aucun ne mesure sa charge.

L'overlay natif (`overlay_natif`) ne sait afficher que les participants du vocal : l'indicateur, « Clip enregistré » et les messages d'erreur sont à afficher
par le front à partir de ces évènements.

## Interface

Tout le front de la fonction est dans `apps/estompe/windows/src/` ; le frontend commun ne la connaît que par `Platform` (un espace de `spaces`,
une fenêtre de `windows`). Sur un build sans la feature (`replay_etat` répond la raison « instant replay absent de ce build »),
l'espace est masqué et aucune autre commande `replay_*` n'est appelée.

| Fichier | Rôle |
|---|---|
| `replay.ts` | types du contrat et logique pure : défauts, lecture des réglages enregistrés, réglages envoyés au moteur, décision d'envoi, tri de la galerie, messages de l'overlay |
| `replay.svelte.ts` | état (`replay`), enregistrement des réglages, `replay_configurer`, écoute des évènements, raccourci global, signal de partage d'écran, actions de la galerie, envoi |
| `SettingsReplay.svelte` | réglages, affichés dans l'espace « Clips » (section `:reglages`) |
| `ReplayNav.svelte`, `ReplayGalerie.svelte`, `ReplayMontages.svelte`, `ReplayEnvoi.svelte` | espace « Clips » : menu latéral, galerie, page « Montages en cours », envoi |
| `ReplayTravaux.svelte` | préparation, envois et exports en cours, en bas de l'espace « Clips » |
| `montage.ts`, `montage.svelte.ts`, `ReplayEditeur.svelte` | éditeur de clips ([`editeur-clips.md`](editeur-clips.md)) |
| `replay-overlay.svelte.ts`, `ReplayOverlay.svelte` | fenêtre d'overlay `replay-overlay` (capacité `src-tauri/capabilities/replay-overlay.json`) |

- **Réglages** : espace « Clips » › Réglages (la recherche des paramètres du compte y mène). Ils sont enregistrés sur l'appareil (`localStorage`,
  clé `estompe.replay`) et relus au lancement, activation comprise : activée, la fonction le reste d'un lancement et d'une mise à jour à l'autre.
  Le micro, la réduction de bruit et le volume viennent de Paramètres › Voix et vidéo (`prefs.micId`, `prefs.noise`, `prefs.micGain`) et ne sont lus que si
  « Enregistrer mon micro » est allumé ; le libellé du micro est celui de `enumerateDevices()`. Chaque changement renvoie `replay_configurer` (un envoi
  identique au précédent est ignoré).
- **Choix hors de portée** : résolutions et cadences refusées par `replay_options` sont grisées, la raison au survol et rappelée sous les choix ; la durée est
  plafonnée à `dureeMaxS` avec `raisonDuree` ; le codec, le débit et la mémoire annoncés sont sous « Détails », replié. Sans encodeur matériel
  (`replay_disponible`), la page affiche la raison et l'interrupteur d'activation est bloqué.
- **Raccourci** : `Alt+F10` par défaut, modifiable dans la page (`SaisieTouche`, composant commun à tous les raccourcis : Échap garde l'ancien, une lettre seule
  est refusée). Il n'est enregistré auprès de Windows que si la fonction est activée, et appelle `replay_sauvegarder`. Pris par un autre programme : la galerie
  et les réglages le disent tant que c'est vrai (`replay.raccourciRefuse`), et il est redemandé à Windows à chaque début de partie.
- **Dossier** : avant d'en changer, une confirmation dit combien de clips restent dans l'ancien (rien n'est déplacé). L'ancien dossier est gardé dans les réglages
  (`dossierPrecedent`) et « Revenir à ce dossier » le reprend. Un export en cours est attendu.
- **Jeux** : la page propose les jeux des clips et les fenêtres ouvertes (`replay_fenetres`), « Parcourir… » en dernier recours.
- **Galerie** : espace « Clips » de la barre des serveurs, toujours visible sur un build qui a la fonction ; un filtre par jeu dans le menu latéral, une recherche
  par nom, jeu ou date dans l'en-tête (`?q=`), une sélection de plusieurs clips (case de la vignette, `Maj` pour une suite).
  Lire (lecteur intégré, message si la webview ne lit pas le fichier, HEVC notamment), renommer, supprimer (toujours avec confirmation, qui nomme les montages touchés), « Faire de la place » quand la place manque
  ou à 90 % (choisit les plus anciens dans la grille, sans rien supprimer), ouvrir le dossier, espace utilisé. Elle se recharge sur `replay://clip`. « Envoyer » et « Raccourcir » sont
  sur la carte, le reste dans « … » et le clic droit. Les travaux en cours sont la liste `replay.travaux` (envois et exports, avec progression et arrêt).
  « Raccourcir » ouvre l'éditeur de clips dans le même espace : voir [`editeur-clips.md`](editeur-clips.md).
- **Envoyer** : depuis une carte, la lecture, ou l'éditeur (« Exporter et envoyer » : la fenêtre s'ouvre pendant l'export, l'envoi part quand il est fini). Choix d'une personne de ses serveurs (la conversation se crée à l'envoi) ou d'un salon texte où l'on peut joindre un fichier
  (`ChoixDestinataire`), puis envoi par `uploadVideoFile` (pourcentage,
  « Arrêter ») et `app.send`. Une fois parti, « Ouvrir » mène à la conversation. `decisionEnvoi` choisit : tel quel (H.264, une piste audio, sous la limite), `replay_vers_h264` (HEVC, deux pistes ou codec inconnu), réencodage
  plus léger proposé au-delà de la limite (`max_video_size` de `GET /me`, passé en `tailleMaxOctets`), refus quand le débit qui tiendrait est sous 300 kbit/s.
- **Partage d'écran** : `replay_partage` suit `voice.screen` (partage natif ou de la webview) tant que la fonction est activée. `suspendre` n'est pas utilisé :
  le front ne mesure pas les i/s du partage.
- **En jeu** : la fenêtre `replay-overlay` (transparente, traversée par les clics, dans le coin haut droit de l'écran du jeu, haut gauche si l'overlay des
  participants occupe le haut droit) montre une pastille « Clips » (« Clips · micro » si ta voix est enregistrée) tant que l'état est `arme`, puis « Clip enregistré », les pauses, les indisponibilités
  (`raison` de `replay://etat`) et les messages de `replay://erreur`. Un message disparaît après la durée d'affichage des messages de l'overlay
  (`prefs.msgSeconds`, même minuterie que l'overlay des messages). La fenêtre n'existe pas tant qu'il n'y a rien à montrer. Une erreur est aussi affichée
  dans la fenêtre principale.

## Journaux

Avec le mode debug, source `replay` : carte graphique et encodeurs trouvés, puis à chaque armement l'encodeur retenu, le codec, la résolution et la cadence
effectives, le débit, la durée ; toutes les 10 secondes les images émises et perdues par cause (retard, encodeur, conversion, avec la dernière erreur de
conversion) et la taille du tampon ; chaque changement d'état avec sa raison ;
chaque clip enregistré ou refusé. L'encodeur journalise ses six premiers évènements (entrées acceptées, sorties lues), un changement de format de sortie et la
première image encodée : un encodeur qui n'accepte que quelques images puis se fige se lit là.

## Vérification

Critères de l'issue. « Test » : test unitaire lancé en CI (`cargo test --lib --features instant-replay replay`, job `estompe-tauri`). « Non vérifié » : code écrit,
compilé pour Windows, jamais exécuté.

| Critère | État |
|---|---|
| C1 durée du clip à 1 s près | découpe à l'image clé (`tampon`) et MP4 (`mp4`, relu par `ffprobe` pendant le développement) : test. Sur un jeu : non vérifié |
| C2 résolution, cadence, moins de 1 % d'images perdues | calculs : test. Compteur dans les journaux : non vérifié |
| C3 perte d'i/s de 5 % au plus | non vérifié |
| C4 aucune écriture avant sauvegarde, mémoire sous le plafond | plafond du tampon : test. Rien n'écrit sur le disque avant une sauvegarde (lecture du code) ; 30 minutes de jeu : non vérifié |
| C5 rien ne tourne sans jeu au premier plan | automate : test. Fermeture réelle des sessions : non vérifié |
| C6 une ou deux pistes audio | MP4 et annexe : test. Micro jamais ouvert s'il est éteint (lecture du code) ; sur appareil : non vérifié |
| C7 micro hors vocal, réduction de bruit | RNNoise et gain : test. Capture WASAPI : non vérifié |
| C8 son du jeu seul | non vérifié (même capture que le partage d'écran natif) |
| C9 synchronisation à 40 ms | horodatage et comblement des silences : test. Sur un clip réel : non vérifié |
| C10 indisponible sans encodeur, choix grisés avec raison | raisons : test. Page des réglages : rendu contrôlé avec des commandes simulées. Lecture du matériel : non vérifié |
| C11 HEVC au-delà de H.264, envoi en H.264 | choix du codec, `hvcC`, arguments ffmpeg : test. Encodeur HEVC et réencodage réels : non vérifié |
| C12 jeux ajoutés et exclus | règle : test. Détection réelle : non vérifié |
| C13 HDR | non vérifié |
| C14 curseur, overlay absent | non vérifié |
| C15 partage d'écran prioritaire | automate : test. Refus réel d'une seconde session : non vérifié |
| C16 deux appuis, deux clips | file d'écriture : test. Effet sur les i/s : non vérifié |
| C17 quota et disque plein | test (aucune suppression, codes d'erreur). Avertissement et suppression confirmée dans la galerie : rendu contrôlé avec des commandes simulées |
| C18 désactivé par défaut, activation gardée d'un lancement à l'autre | défauts et relecture des réglages : test (Rust et `replay.test.ts`) |
| C19 logique sans GPU testée en CI | test |

Points d'attention pour le premier essai sur appareil :

- texture de Windows Graphics Capture donnée telle quelle au Video Processor (certains pilotes exigent une copie) ;
- MFT matériel : ordre des réglages, présence des paramètres de séquence, une unité AAC par échantillon de sortie ;
- MFT matériel : quand `ProcessOutput` répond « changement de format », le type de sortie est reposé puis la sortie est relue dans le même évènement
  (sans relecture, l'encodeur attend indéfiniment) ; vu sur `AMDh264Encoder`, qui n'acceptait que trois images, correctif non vérifié sur appareil ;
- MFT matériel : la configuration suit celle de l'encodeur Media Foundation de ffmpeg (`libavcodec/mfenc.c`) : réglages `ICodecAPI` avant le type de sortie, types
  repris de ceux que l'encodeur propose puis ajustés (taille, cadence, profil, débit), première image marquée discontinuité et image clé. Les types ne portent
  plus les attributs de couleur ; non vérifié sur appareil ;
- MFT matériel : `AMDh264Encoder` prend une image de la réserve Media Foundation puis n'émet plus aucun évènement (vu sur Radeon RX 7800) ; cause inconnue, d'où le
  repli sur les autres entrées, non vérifié sur appareil ;
- retard propre à l'encodeur AAC (les horodatages de sortie du MFT sont repris tels quels) ;
- sans annulation d'écho, le son des enceintes peut repasser dans la piste micro ;
- profil de build `opt-level = "s"` : coût de RNNoise et de l'écriture MP4 à mesurer.
