# IA locale

Discussion, images, vidéos et agents de code, **sur l'appareil**. Aucun appel au serveur de Plbls, et l'espace s'ouvre sans compte.

```mermaid
flowchart LR
  I[Espace IA] -->|discussion| L[llama.cpp]
  I -->|images, vidéos| D[stable-diffusion.cpp]
  I -->|gros modèles MoE| S[Strata, expérimental]
  I -->|agents| A[Atelier : Pi, Claude Code]
  I <--> C[(Coffre chiffré par code PIN)]
  H[Hugging Face] -->|modèles| M[(Modèles, en clair)]
  M --> L & D
  L -.->|si autorisé| W[Recherche DuckDuckGo]
```

| | Windows | Android |
|---|---|---|
| Discussion | processus `llama-server` | bibliothèque dans l'app, sur le processeur |
| Images, vidéos, Atelier, Strata | oui | non |
| Recherche web, réglages par modèle | oui | non |

## Ce qui sort de l'appareil

| Cas | Quoi |
|---|---|
| Téléchargements | modèles et moteurs, vérifiés par SHA-256 |
| Recherche web | le texte cherché, après accord, jusqu'au verrouillage |
| « Envoyer à… » | l'image ou la vidéo choisie |
| Atelier avec un modèle en ligne ou Claude Code | des fichiers du dossier ; la page le dit |

## Moteurs

- **Un seul à la fois.** En démarrer un arrête les autres.
- Chacun écoute sur `127.0.0.1`, sur un port libre et avec une clé tirée au hasard.
- Versions et sommes sont dans `paquet` (`ia/moteur.rs`). Pour changer : adresse, dossier et somme ensemble.
- **Android** : les structures C de `bibliotheque.rs` sont recopiées de la version épinglée. Changer de version oblige à les comparer aux en-têtes. Un test contrôle leurs tailles.
- **Windows** : llama.cpp se met aussi à jour depuis les réglages, avec un retour possible à la version épinglée.
- Certaines options libres sont refusées (`OPTIONS_INTERDITES`) : adresse, port, clé, modèle, accès à des fichiers.
- **Strata** : l'app pilote sa commande `strata` et relit son catalogue avant chaque lancement, car ses cartes changent de numéro. Version dans `CONTROLE` (`ia/strata.rs`).

## Données

- Code de 6 à 12 chiffres, clé Argon2id, XChaCha20-Poly1305. La clé n'existe qu'en mémoire.
- Verrouillage après 10 minutes sur téléphone, une heure sur ordinateur, réglable.
- Code oublié : « Tout effacer » supprime les données et garde les modèles.
- L'état du moteur est gardé chiffré par discussion, pour ne pas tout relire. Sous Windows, il n'est en clair que pendant l'échange avec le moteur.

## Modèles

- Un téléchargement coupé reprend. Si le fichier a changé en ligne, il repart de zéro.
- Un modèle en plusieurs parties compte pour un seul.
- « Tourne bien », « lentement » ou « trop gros » vient de la mémoire de la carte, puis de la mémoire vive.
- La mémoire annoncée est une estimation haute. La vitesse est recalée sur les mesures déjà faites.
- Un fichier `mmproj` du même dépôt permet de lire les images.
- Vidéos : seules les familles de `FAMILLES_VIDEO` fonctionnent (Wan 2.2, FastWan).

## Discussion

```mermaid
flowchart TD
  Q[Message] --> R{Contexte rempli à 75 % ?}
  R -->|oui| S[Résumé des anciens messages]
  R -->|non| M[Modèle]
  S --> M
  M -->|appel d'outil coché| O[Recherche web, image, vidéo]
  O --> M
  M -->|boucle, réflexion trop longue, réponse vide| X[Arrêt et nouvel essai]
  M --> F[Réponse]
```

- « Aider les petits modèles » ajoute ces garde-fous, sauf pour les modèles SVG.
- La consigne donne la date sans l'heure : l'heure casserait le cache du moteur.
- Trois recherches par réponse. Les adresses locales sont refusées, redirections comprises.
- Fichiers joints : images, PDF sans reconnaissance de texte, `.docx`, texte et code.

## Atelier

Des sessions d'agent dans un dossier de projet.

| Programme | Ce que c'est |
|---|---|
| Pi | installé par l'app avec son propre Node. Modèles locaux, ou en ligne avec une clé. **Il exécute tout sans demander** |
| Claude Code | la commande déjà installée, avec l'abonnement de la personne |
| En équipe | Opus dirige, des modèles locaux et Haiku codent |

```mermaid
flowchart LR
  P[Plan d'Opus, validé par la personne] --> D[Petites tâches, chacune dans son worktree]
  D --> R[Relecture par un modèle d'un autre éditeur]
  R -->|à corriger, 2 tours| D
  R -->|bon| I[Intégration]
  I --> C[Build, lint et tests]
  C -->|échec| D
  C --> F[Branche atelier/id, à pousser soi-même]
```

- En équipe, la session travaille dans un worktree : le dossier de la personne n'est pas touché.
- Les clés des fournisseurs sont dans le coffre, et passées seulement à Pi.
- Verrouiller arrête les sessions.
- « Aider les petits modèles » installe neuf extensions de little-coder, vérifiées sur la version épinglée (`RENFORT_VERSION`).

## Où regarder

| Sujet | Fichiers |
|---|---|
| Rust | `apps/estompe/crates/core/src/ia/` : `coffre`, `moteur`, `modeles`, `materiel`, `gabarit`, `ressources`, `web`, `strata`, `bibliotheque`, `atelier` |
| Interface | `web/estompe/src/sections/ia/` : `ia.ts` (logique), `ia.svelte.ts` (état), `atelier.ts` |
| Pont | `platform.ia`, `apps/estompe/crates/core/ts/ia.ts` |

Essai réel du moteur en bibliothèque, sous Linux :

```sh
IA_TEST_LIBS=<dossier des .so> IA_TEST_MODELE=<fichier.gguf> cargo test -- --ignored
```
