# Lecture et transcodage

## Quel flux ?

```mermaid
flowchart TD
  A[Qualité Originale ?] -->|non| R[Réencodage H.264]
  A -->|oui| B{Conteneur, vidéo et son lisibles par l'appareil ?}
  B -->|oui| D[Lecture directe du fichier]
  B -->|non| C{Vidéo lisible ?}
  C -->|oui| K[Recopie de la vidéo, son converti]
  C -->|non| R
```

- H.264 en 10 bits est toujours réencodé : presque aucun navigateur ne le lit. HEVC demande que l'appareil annonce `hevc`, ou `hevc10` en 10 bits.
- Si l'appareil échoue quand même, le lecteur rouvre un flux réencodé et retient ce refus une semaine.
- « Originale » est conseillée : elle seule permet la lecture directe et la recopie.
- Sous-titres texte convertis en WebVTT. Les sous-titres image (PGS, VobSub) ne sont pas proposés.
- Sur le CPU : Originale et 1080p à qualité constante, 720p et 480p à débit visé.

## Segments

| | Réencodage sur le CPU | Recopie, ou mode matériel |
|---|---|---|
| Découpage | grille fixe de 4 s, identique pour tous | dépend du point de départ |
| Liste HLS | complète dès l'ouverture | écrite au fil de l'eau |
| Départ | multiple de 4 s précédent | recopie : image clé précédente, renvoyée dans `offset` |
| Saut loin en avant | ffmpeg déplacé | flux rouvert |

La grille fixe permet de partager un transcodage entre spectateurs et de garder des segments sur l'appareil. Ne pas la modifier sans lire [`hls-segments-differents-selon-le-depart`](../erreurs/hls-segments-differents-selon-le-depart.md) et [`hls-reprise-a-la-mauvaise-position`](../erreurs/hls-reprise-a-la-mauvaise-position.md).

Même fichier, même qualité et même piste audio : un seul ffmpeg pour plusieurs flux. Il s'arrête avec le dernier.

## Charge du serveur

```mermaid
flowchart LR
  F[ffmpeg travaille] -->|5 min d'avance sur la lecture| P[Suspendu]
  P -->|le lecteur se rapproche| F
  F -->|disque presque plein| E[Efface ce qui est loin derrière]
  E -->|toujours plein| X[Arrête le transcodage sans lecteur le plus lourd]
```

| Variable | Rôle |
|---|---|
| `ENTRACTE_MAX_TRANSCODAGES` | réencodages en cours, suspendus compris |
| `ENTRACTE_TRANSCODE_VITESSE` | vitesse maximale, en multiple du temps réel |
| `ENTRACTE_TRANSCODE_THREADS` | cœurs laissés à libx264, 0 pour tous |
| `ENTRACTE_TRANSCODE_MAX_GO` | place du dossier temporaire |
| `ENTRACTE_MAX_FLUX` | lectures par personne |
| `ENTRACTE_INACTIVITE_SECONDES` | délai avant de fermer un flux muet |

## Préchargement

| Réglage | Avance |
|---|---|
| Normal | 60 secondes, dans le navigateur |
| Long | 15 minutes, 2 Go au plus |
| Tout le film | jusqu'à la fin, 16 Go au plus |

- Les segments sont gardés sur l'appareil et reconnus par la clé `cache` du flux.
- Une demande en avance (`?avance=1`) ne déplace jamais ffmpeg : elle reçoit 404 et réessaie. Une requête muette 10 secondes est refaite.
- Tampon et préchargement ne pèsent pas en lecture directe : le navigateur décide seul.

## Pannes

Une coupure passagère rouvre le flux à la même position, après 1, 2, 4, 8, 15 puis 15 secondes. Une erreur définitive s'affiche avec sa cause. Les journaux du serveur donnent la fin de l'erreur de ffmpeg et les segments servis en retard.

Si aegis est injoignable, une lecture en cours continue 10 minutes au plus. Tout le reste est fermé.

## Salon cinéma

Quand un participant attend des données plus d'une seconde, la séance se met en pause pour tous. Elle reprend quand chacun a 5 secondes d'avance, ou a quitté le salon.

## Diffusion sur une télé

- Web : API Remote Playback du navigateur, Chromecast avec Chrome et Edge, AirPlay avec Safari.
- App Android : SDK Google Cast (`Diffusion.kt`), liste des télés dans le lecteur (`ChoixTele.svelte`). Android 17 demande la permission `ACCESS_LOCAL_NETWORK` pour trouver la télé. Une vidéo autre que H.264 est rouverte réencodée avant l'envoi.
- La télé lit l'URL elle-même. Le jeton signé de l'URL ouvre le flux, et `/stream/…` accepte toute origine.
- Web : le flux est rouvert dans le lecteur natif, où chaque saut rouvre un flux. Les sous-titres ne suivent pas.

## Accélération matérielle

`ENTRACTE_TRANSCODE_MODE` : `cpu`, `vaapi` (Intel, AMD), `qsv` (Intel) ou `nvenc` (NVIDIA). Le mode est essayé au démarrage. En cas d'échec, Entracte passe sur le CPU et le signale.

1. Repérer le matériel : `lspci | grep -iE 'vga|3d'` et `ls /dev/dri`.
2. Intel ou AMD : donner `/dev/dri/renderD128` au service, et le groupe propriétaire du périphérique (`group_add`).
3. NVIDIA : NVIDIA Container Toolkit sur l'hôte, puis `deploy.resources.reservations.devices` sur le service.
4. Redéployer, vérifier le mode actif dans l'administration, mesurer plusieurs lectures en 1080p, puis régler `ENTRACTE_MAX_TRANSCODAGES`.
