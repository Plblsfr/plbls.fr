# Dictée vocale

Écrit ce que la personne dit, au fil de la voix, en français. Même modèle partout : Nemotron 3.5 ASR Streaming avec sherpa-onnx.

```mermaid
flowchart TD
  M[Micro] --> I{Dans l'IA locale ?}
  I -->|oui| A[Sur l'appareil, toujours]
  I -->|non| S{Serveur disponible ?}
  S -->|oui| D[Serveur]
  S -->|non| W{App Windows ou Android, modèle installé ?}
  W -->|oui| A
  W -->|non| X[Le texte écrit reste, un message prévient]
```

Le son reste en mémoire jusqu'à la fin : si la connexion tombe, l'appareil le rejoue. Il n'est ni enregistré ni journalisé.

| Où | Code |
|---|---|
| Serveur | `api/estompe/dictee`, service `dictee`, joint seulement par `estompe-api` |
| Relais | bloc `dictee` : `GET /ws/dictee?ticket=…` |
| Appareil | `apps/estompe/crates/core/src/dictee.rs`, environ 700 Mo à télécharger |
| Interface | `web/apps/estompe/lib/dictee*.ts`, `BoutonDictee.svelte` |

## Protocole

| Sens | Contenu |
|---|---|
| Client | trames binaires PCM 16 bits, mono, 16 kHz, 64 Kio au plus, puis le texte `fin` |
| Serveur | `{"texte": "…", "fin": false}` : tout le texte depuis le début, il remplace le précédent |
| Refus | 401 `bad_ticket`, 409 `dictation_active`, 501 `dictation_disabled`, 503 `dictation_busy` |

## Régler le serveur

`DICTEE_FILS`, `DICTEE_SIMULTANEES`, `DICTEE_DUREE_MAX` et `BLOCK_DICTEE` dans `plbls.env`. Compter 1 Go de mémoire. Si le calcul va moins de 3 fois plus vite que la voix, `DICTEE_SIMULTANEES=1`. Sous 1,5 fois, `BLOCK_DICTEE=false`.

Le modèle est sous licence OpenMDW-1.1 : garder ses licences dans l'image (`/app/licences`).
