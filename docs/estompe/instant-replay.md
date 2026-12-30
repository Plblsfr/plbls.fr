# Clips de jeu (app Windows)

L'app garde en mémoire les dernières secondes d'un jeu. Un raccourci (`Alt+F10`) les enregistre en MP4. Éteint par défaut. Rien ne passe par le serveur.

```mermaid
flowchart LR
  J[Fenêtre du jeu] -->|Windows Graphics Capture| G[Conversion sur la carte graphique]
  G --> E[Encodeur matériel]
  S[Son du jeu, et micro si demandé] --> A[AAC]
  E --> T[(Tampon en mémoire)]
  A --> T
  T -->|raccourci| F[Clip MP4, vignette, fiche]
```

## Règles

- **Aucune image ne passe par le processeur**, sauf en dernier recours. Sans encodeur matériel, la fonction est indisponible.
- Seule la fenêtre du jeu est capturée : ni le bureau, ni l'overlay.
- Rien ne s'écrit sur le disque avant une sauvegarde.
- Micro éteint : aucun périphérique n'est ouvert.
- **Le moteur ne supprime jamais un clip.** Quota atteint : la sauvegarde est refusée, et l'app propose les plus anciens.
- Tout appel Windows reste dans `replay/win/`. La logique testable est ailleurs.

## États

```mermaid
stateDiagram-v2
  [*] --> inactif
  inactif --> arme : jeu au premier plan
  arme --> pause : jeu en arrière-plan, ou partage d'écran prioritaire
  pause --> arme : retour
  arme --> inactif : jeu fermé, tampon vidé
  inactif --> indisponible : pas d'encodeur, ou jeu qui refuse la capture
```

En pause, le tampon est gardé. Il est vidé si le jeu change de taille ou si un réglage vidéo ou audio change.

## Choix de l'encodeur

```mermaid
flowchart TD
  A{Carte AMD ?} -->|oui| B[Essai d'AMF dans un second processus]
  B -->|réussi| C[AMF]
  B -->|plante, ou 20 s sans réponse| D[Media Foundation]
  A -->|non| D
  D -->|muet pendant 2 s| E[Autre façon de donner les images]
  E -->|toutes échouent| X[Arrêt, gpu-sature]
```

- AMF appelle le pilote sans filet : une erreur ferme le programme. D'où l'essai `--essai-amf` à part, une fois par lancement.
- Second garde-fou : `estompe-amf.txt`, dans le dossier des journaux. Si l'app s'est arrêtée pendant l'ouverture d'AMF, il n'est plus essayé jusqu'à la version suivante.
- H.264 si possible, sinon HEVC. Un réglage hors de portée prend la valeur la plus proche, et `replay_etat` dit laquelle.
- Débit constant, une image clé par seconde, sans images B.

## Partage d'écran

Avec `livekit-native`, le partage natif prend la même chaîne (`win/diffusion.rs`, `direct.rs`) et envoie à LiveKit des images déjà encodées. S'il ne peut pas l'ouvrir, il revient à l'encodage par le processeur, et la notification le dit.

## Fichiers

| Où, dans le dossier des clips | Quoi |
|---|---|
| `<Jeu> AAAA-MM-JJ HH-MM-SS.mp4` | le clip, piste « Jeu » et piste « Micro » |
| `.estompe/<clip>.mp4.json`, `.jpg` | fiche et vignette |
| `.estompe/envoi/` | copies allégées pour l'envoi, effacées ensuite |
| `.estompe/projets/` | montages ([éditeur](editeur-clips.md)) |

Le dossier est `Vidéos/Plbls`, ou `Vidéos/Estompe` s'il existe déjà. Renommer ou supprimer un clip fait de même pour ses fichiers.

## Où regarder

| Sujet | Fichiers |
|---|---|
| Moteur | `apps/estompe/windows/src-tauri/src/replay/` |
| Détection des jeux | `apps/estompe/windows/src-tauri/src/jeux/` |
| Capture, encodeurs, son | `replay/win/{capture,gpu,amf,encodeur,son}.rs`, `garde.rs` |
| Tampon, écriture, galerie | `replay/{tampon,ecriture,mp4,galerie}.rs` |
| Commandes `replay_*` et leurs types | `apps/estompe/windows/src/replay.ts` |
| Interface | `apps/estompe/windows/src/Replay*.svelte`, `replay.svelte.ts` |

La fonction est derrière la feature cargo `instant-replay`, que les scripts de construction activent (`INSTANT_REPLAY=0` la retire). Elle doit compiler pour mingw, MSVC et, pour les tests, Linux :

```sh
cd apps/estompe/windows/src-tauri && cargo test --lib --features instant-replay replay
```

## Quand ça ne marche pas

Activer le mode debug et lire la source `replay` : encodeur retenu, entrée utilisée, images perdues et leur cause toutes les 10 secondes.

| Code | Sens |
|---|---|
| `capture-refusee` | le jeu refuse la capture, ou plein écran exclusif |
| `capture-en-retard`, `encodeur-sature`, `conversion` | plus de 20 % d'images perdues, avec la cause |
| `gpu-sature`, `sans-encodeur` | encodeur refusé, arrêté ou absent |
| `amf-desactive` | le garde-fou a coupé AMF |
| `image-changee` | le jeu a changé de taille |

Les tests ne couvrent pas le matériel : deux cartes graphiques, HDR, effet sur les images par seconde se contrôlent sur un vrai PC. Sans annulation d'écho, le son des enceintes peut entrer dans la piste micro.
