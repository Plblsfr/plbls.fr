# Éditeur de clips (app Windows)

« Raccourcir », dans la [galerie des clips](instant-replay.md), ouvre un montage : assembler, couper, changer la vitesse, recadrer, écrire, régler le son, exporter un **nouveau** MP4. Les clips d'origine ne sont jamais modifiés.

```mermaid
flowchart LR
  C[Clips] --> P[Préparation : pistes audio, aperçu H.264 si besoin]
  P --> E[Éditeur, dans la webview]
  E <-->|chaque modification| J[("Projet, .estompe/projets")]
  E -->|montage et images des textes| R[Rust : validation et plan]
  R --> F[ffmpeg, à part et en priorité basse]
  F --> M[Nouveau clip]
```

## Règles

- **Le montage reçu n'est jamais cru** : Rust revalide tout.
- **Tout se compte en images**, jamais en secondes, pour l'aperçu comme pour l'export.
- **La géométrie existe deux fois**, dans `montage.ts` et `montage.rs`, avec les mêmes cas de test. Changer les deux ensemble.
- **Le texte est une image** dessinée par la webview, à la taille exacte de la sortie. L'export porte ainsi les mêmes lettres que l'aperçu.
- Le suivi d'un export passe seulement par ses évènements.
- Limites : 20 clips, 30 minutes, 50 textes, 500 passages.

Erreurs déjà commises : `ls docs/erreurs | grep -E 'clips|ffmpeg'`.

## Projet

```json
{
  "version": 2,
  "nom": "Soirée du 11",
  "segments": [{ "source": "Jeu 2026-11-12 09-14-03.mp4", "debut": 0.5, "fin": 2, "garde": true, "vitesse": 1, "muet": false }],
  "volumes": { "Jeu 2026-11-12 09-14-03.mp4": [{ "volume": 0.5, "muet": false }] },
  "textes": [{ "contenu": "Bien joué", "police": "Bricolage Grotesque", "taille": 0.08, "couleur": "#ffffff", "habillage": "contour", "x": 0.5, "y": 0.82, "debut": 2, "fin": 5 }],
  "cadre": { "x": 0.34, "y": 0, "l": 0.31, "h": 1, "rapport": "9:16" },
  "sortie": { "hauteur": null, "ips": null }
}
```

| Champ | Unité |
|---|---|
| `segments` | secondes dans le clip ; le résultat est la suite des passages gardés |
| `textes` | temps en secondes du montage final ; place et taille en fractions du cadre |
| `cadre` | fractions de l'image du premier clip |
| `sortie` | `null` : taille du cadre et cadence du premier clip |

Un clip disparu est signalé, et le reste s'ouvre. Un ancien projet (version 1) est converti à la lecture.

## Export

H.264 et AAC, cadence constante, jamais plus grand que l'original. Rust construit un seul graphe ffmpeg :

```mermaid
flowchart LR
  A[Chaque passage : images, vitesse, toile, cadre] --> C[concat]
  B[Son : volumes, vitesse, silence si muet] --> C
  C --> T[Textes incrustés] --> S[MP4]
```

- Un passage qui revient en arrière dans un clip prend une entrée de plus.
- Encodeurs essayés dans l'ordre : `h264_nvenc`, `h264_amf`, `h264_qsv`, `h264_mf`, puis `libopenh264` (logiciel, signalé). Un échec en route reprend avec le suivant.
- Un graphe trop long pour Windows (30 000 caractères, plusieurs dizaines de passages) est refusé avec un message.

## Où regarder

| Sujet | Fichiers, sous `apps/estompe/windows/` |
|---|---|
| Modèle et logique, types | `src/montage.ts` |
| État, enregistrement, export | `src/montage.svelte.ts` |
| Écrans | `src/ReplayEditeur.svelte`, `src/ReplayMontages.svelte` |
| Validation, graphe, commandes `montage_*` | `src-tauri/src/replay/montage.rs` |

Les tests Rust exportent de vrais clips de synthèse et les relisent image par image. Ils sont ignorés sans ffmpeg. Les encodeurs du PC et l'aperçu dans WebView2 se contrôlent sur Windows.
