# IA locale

Espace « IA locale » des apps Tauri : discussion avec un modèle de langage, fichiers joints et génération d'images et de vidéos (Windows seulement), entièrement sur l'appareil.
Aucun appel au serveur d'Estompe, et le temps passé n'est pas compté par Sablier. Une image ou une vidéo ne sort que par un geste volontaire (« Envoyer à… » dans sa fenêtre, voir « Interface »). Accessible sans compte (lien sur l'écran de connexion et hors ligne).
Seule sortie vers internet hors téléchargements : la recherche web, si la personne l'autorise (voir plus bas).

## Moteurs

Moteurs officiels, épinglés par version et somme SHA-256 dans `apps/estompe/crates/core/src/ia/moteur.rs` (`paquet`), téléchargés à la première utilisation dans `%LOCALAPPDATA%\fr.plbls.estompe\ia\moteurs\` :

| Usage | Projet | Archive |
|---|---|---|
| Texte, lecture d'images | [llama.cpp](https://github.com/ggml-org/llama.cpp) `llama-server` | `llama-b13435-bin-win-vulkan-x64.zip` |
| Génération d'images et de vidéos | [stable-diffusion.cpp](https://github.com/leejet/stable-diffusion.cpp) `sd-server` | `sd-master-bb5af6a-bin-win-vulkan-x64.zip` (release `master-1247-bb5af6a`) |

Builds Vulkan : carte graphique NVIDIA, AMD ou Intel, repli sur le processeur. Chaque moteur tourne comme un processus enfant sans console,
lié à `127.0.0.1` sur un port libre avec une clé d'API tirée au hasard, journaux réduits aux avertissements (`ia/moteurs/<genre>.log`, sans les messages).
Il est relancé quand le modèle, le projecteur, la taille du contexte ou les réglages du moteur changent, arrêté au verrouillage et à la fermeture d'Estompe.
llama.cpp ajuste seul les couches sur la carte graphique et le contexte à la mémoire (`--fit`, défaut : sur un modèle MoE, les experts passent d'abord en mémoire vive) et libère le modèle après 10 minutes sans demande.

### Strata (Windows, expérimental)

[Strata](https://github.com/Niko1221/Strata) (MIT) est un moteur à part pour quelques gros modèles MoE : la carte graphique garde les experts les plus utilisés, le processeur calcule les autres en même temps.
Estompe ne reprend pas son code : il pilote sa commande `strata` (`apps/estompe/crates/core/src/ia/strata.rs`).

- Installation (Paramètres › Moteurs) : archive `strata-control-<version>-windows-x86_64.zip` de la release, épinglée dans `CONTROLE` (URL et SHA-256), extraite dans `ia/moteurs/strata-<version>/` (Python 3.12 privé compris).
- Catalogue : celui de Strata, lu par l'outil `strata_models` de son serveur MCP (`python tools/strata_mcp.py --root ia/moteurs/strata-catalogue --src <dossier de Strata>`, JSON-RPC sur stdin/stdout),
  avec la taille à télécharger, la mémoire demandée et l'estimation pour ce PC ; les tailles marquées non proposées et les familles indisponibles sont écartées.
  Gardé dans `ia/modeles/strata/catalogue.json`, relu par « Actualiser ». La carte graphique utilisable qui a le plus de mémoire (`this_pc.gpus` de la même réponse) est gardée dans `ia/modeles/strata/carte`
  et passée en `--gpu` au lancement : sans elle, le moteur HIP prend la carte 0, souvent la puce intégrée au processeur, pour laquelle il n'est pas compilé.
  Le catalogue est relu juste avant chaque lancement : Strata ne numérote les cartes comme HIP qu'une fois son moteur HIP installé (avant, c'est l'ordre des cartes de Windows).
  Si le moteur refuse quand même la carte (« is not an architecture this Strata engine was compiled for »), Estompe relit la carte et relance une fois. Identifiants `strata:<famille>/<taille>` dans les discussions.
- Fichier de l'appareil : le bouton « Strata » d'un modèle de texte GGUF lance `strata launch --model-path <fichier> --custom-label <fichier>` (identifiant `strata:fichier/<fichier>`) ;
  le bouton ne paraît que pour les architectures GGUF que Strata lit (`ARCHITECTURES` : qwen35moe, qwen4exp, inkling2, inkling2_loop, hy_v4_flash, nemochonk), vérifiées aussi avant le lancement ; Strata refuse encore une quantification qu'il ne connaît pas.
  « Préparer » lance `strata launch --family … --model … --data-dir ia/modeles/strata/<famille>--<taille> --access local --port <libre> --api-key-env … --yes --no-tui --restart`
  (avec `--context` si la discussion en fixe un) : Strata télécharge et vérifie lui-même le moteur pour la carte (dans `ia/moteurs/strata-composants`, `STRATA_COMPONENTS_DIR`) et le modèle, puis sert en arrière-plan. Les modèles et la sortie de Strata s'affichent dans la page Modèles (type Texte, une fois Strata installé).
  Un modèle qui a servi une fois est marqué préparé (`.estompe-pret`, qui garde son nom et sa taille) et apparaît dans les discussions ; supprimer le modèle efface son dossier (pas le fichier GGUF d'origine).
- Discussion : même requête `/v1/chat/completions` que llama-server, sur le serveur de Strata. Les réglages par modèle et le projecteur ne s'appliquent pas.
- Un seul moteur à la fois : démarrer Strata arrête llama-server, sd-server et le routeur de l'Atelier, et l'inverse. `strata launch --stop` à l'arrêt (verrouillage, fermeture, bouton Arrêter).
- Mettre à jour : changer l'URL, le dossier, la version et la somme dans `CONTROLE` (les sommes sont dans `strata-feed.json` ou `SHA256SUMS.txt` de la release), puis relancer « Actualiser » pour vérifier le catalogue (l'outil `strata_models` et ses champs `families`, `sizes`, `model`, `download_gb`, `ram_needed_gb`, `on_this_pc`, `offered`).

### Mise à jour de llama.cpp (Windows)

Page Réglages de l'IA › Mise à jour du moteur des discussions : « Rechercher une mise à jour » lit les publications de `ggml-org/llama.cpp` (`api.github.com/…/releases`, appelé par le Rust de l'app) et prend la plus récente au nom `bNNNN`, ni brouillon ni préversion (les versions `vX.Y.Z` n'ont pas de binaires),
garde l'archive `llama-<bNNNN>-bin-win-vulkan-x64.zip` seulement si son adresse est celle des publications de `ggml-org/llama.cpp`, et la vérifie avec la somme `digest` (SHA-256) que GitHub publie.
Elle est installée dans `ia/moteurs/llama-<bNNNN>-maj/`, la version active est écrite dans `ia/moteurs/texte.version` (la précédente mise à jour est supprimée).
« Revenir à … » supprime ces deux éléments : la version épinglée dans `paquet` reprend.
Une mise à jour plus ancienne que la version épinglée (après une mise à jour de l'app) est ignorée. Installer une version épinglée supprime les dossiers des versions épinglées précédentes. Pas de mise à jour sur Android : les structures C de `bibliotheque.rs` correspondent à la version épinglée.

### Réglages par modèle

Colonne de la discussion › « Détails techniques » › « Moteur et échantillonnage » (Windows) : réglages propres à chaque fichier de modèle, chiffrés dans l'index (`reglagesModeles`).
- Moteur (`OptionsTexte` de `moteur.rs`, validées par `valider`) : `-ngl`, `--n-cpu-moe`, `--cpu-moe`, `-ot` (16 règles au plus), `-t`, `-b`, `-ub`, `-fa`, `-ctk`/`-ctv`, `--no-mmap`, `--mlock`
  et des options libres séparées par des espaces. Les options qui fixent l'adresse, le port, la clé, le modèle ou un accès à des fichiers servis (`OPTIONS_INTERDITES`) sont refusées.
- Échantillonnage, ajouté au corps de la requête : `top_p`, `top_k`, `min_p`, `repeat_penalty`, `presence_penalty`, `max_tokens`, et `chat_template_kwargs.enable_thinking` pour la réflexion. La température reste propre à la discussion.
- Réglages conseillés (`CONSEILS` de `ia.ts`) : Qwen4 MoE (`-ot per_layer_token_embd=CPU`, top-p 0,95, top-k 20, min-p 0).

### Android

Android interdit d'exécuter un binaire téléchargé : le moteur de texte y est chargé comme bibliothèque dans le processus d'Estompe
(`crates/core/src/ia/bibliotheque.rs`, appels C de `llama.h` et `mtmd.h`). Archive officielle `llama-b13435-bin-android-arm64.tar.gz`
(environ 90 Mo) ; seules `libggml-base.so`, `libggml.so`, `libggml-cpu-android_*.so`, `libllama.so` et `libmtmd.so` sont gardées, en lecture seule.
Calcul sur le processeur (8 fils au plus), échantillonnage min-p puis température, cache du début de la discussion réutilisé d'un message à l'autre,
balises `<think>` séparées en réflexion. Pas de génération d'images ni d'import de fichier local : les modèles viennent de Hugging Face.
Les structures C sont recopiées de la version épinglée : un test vérifie leurs tailles et décalages. Changer de version oblige à les comparer aux en-têtes.
Test réel sur Linux (`generation_reelle`, ignoré par défaut) : `IA_TEST_LIBS=<dossier des .so de l'archive ubuntu-x64> IA_TEST_MODELE=<fichier.gguf> cargo test -- --ignored`.

Mettre à jour un moteur : changer l'URL, le dossier et la somme (`sha256sum` de l'archive) dans `paquet`.

## Interface

L'espace s'ouvre sur l'accueil (`IaAccueil.svelte`) : une seule zone de saisie et ses modes (Discuter, Créer une image, Créer une vidéo, Atelier, selon ce que la plateforme propose).
La demande et ses fichiers passent à la page de l'outil par sa saisie (`partir: true`), envoyée toute seule dès que l'IA est prête (`ia.pret`) : discussion envoyée, image ou vidéo lancée. L'Atelier est prérempli.
La Bibliothèque (`IaBibliotheque.svelte`, section `bibliotheque`) liste discussions, images, vidéos et sessions de l'Atelier (`productions` de `ia.ts`), avec filtres et recherche dans les titres et les mots des discussions (`recherche` de l'index chiffré) ;
le panneau montre l'accueil, la Bibliothèque, les 15 discussions et sessions les plus récentes, puis les outils. Une nouvelle discussion vide s'ouvre par la section `discussion`, une image ou une vidéo précise par `i-<nom>` ou `v-<nom>`.

- Champ commun aux cinq pages : `IaChamp.svelte` (texte, fichiers joints, glisser-déposer sur toute la page, envoi, arrêt). Le texte et les fichiers vivent dans `ia.brouillons`, un par page et par discussion ;
  ils sont écrits dans le coffre (`brouillons`) au verrouillage et quand l'app passe en arrière-plan.
- Choix de l'IA : `IaChoixModele.svelte`, un bouton au nom du modèle dans la ligne du champ. `nomLisible` et `nomParmi` donnent un nom simple (« Qwen3 8B »), avec la taille si deux fichiers ont le même.
- Colonne « Modèle et réglages » : `IaPanneau.svelte`, fermée au départ, choix gardé dans `prefs.iaReglages`. Sous 1180 px elle passe par-dessus la page, avec un voile, et se ferme avec Échap ou Retour.
- Tout ce qui est technique (fichier, quantification, contexte, température, moteurs) est sous un « Détails techniques » fermé (`.ia-technique`).
- Erreurs : `direErreur` de `ia.ts` traduit les messages du natif et range le texte d'origine dans les détails ; une annulation n'affiche rien.
- Fenêtre d'une image ou d'une vidéo (`IaFenetre.svelte`) : enregistrer, modifier, supprimer, et « Envoyer à… » (`IaEnvoi.svelte`, seulement avec un compte) qui joint le fichier au message d'une conversation sans l'envoyer.
- Fin d'une image, d'une vidéo ou d'un téléchargement ailleurs que sur sa page : message avec « Voir », point sur l'icône de l'IA (`pastille` de l'espace) et notification du système, sans la description.

### Premier lancement

Sans moteur ou sans modèle, la page (`IaPremier.svelte`) propose un seul bouton « Télécharger » : `ia.preparer` installe le moteur puis les fichiers conseillés, et la demande part à la fin.
- Discussion : `iaConseillee` prend la plus grande de `IA_CONSEILLEES` (Gemma 3 27B, 12B, 4B, Qwen3 VL 2B, toutes avec leur fichier de lecture des photos) qui tient dans la carte graphique, sinon une des deux petites si elle tient dans la moitié de la mémoire vive.
- Images : Z-Image Turbo et ses composants. Vidéos : la première de `FAMILLES_VIDEO`.
- Mémoire : `ia_ressources`, qui lit la taille de la carte dans le registre de Windows tant que le moteur n'est pas installé.

## Ressources en direct

Pendant qu'un modèle de texte est chargé, la discussion interroge `ia_ressources` chaque seconde (`crates/core/src/ia/ressources.rs`) et affiche dans les détails techniques de sa colonne
la RAM du moteur, sa VRAM et les débits disque. Windows : mémoire de travail de llama-server (`GetProcessMemoryInfo`), compteurs PDH `GPU Process Memory(pid_<pid>_*)\Dedicated Usage`
et `PhysicalDisk(_Total)` (lecture et écriture de tout le système, pagination du modèle comprise) ; VRAM totale lue par `--list-devices`. Android et Linux : `/proc/<pid>/status` (VmRSS) et `/proc/<pid>/io`,
pid de l'app sur Android (moteur chargé en bibliothèque), sans VRAM. Au-delà de 50 Mo/s lus pendant une réponse, la discussion signale que le modèle déborde sur le disque.

## Contexte et mémoire

Les détails techniques de la discussion montrent la vitesse et le contexte utilisé sur le contexte total. Le choix de la taille du contexte (« Mémoire de la discussion ») donne pour chaque taille la mémoire
du cache K/V : `ia_gabarit` (`crates/core/src/ia/gabarit.rs`) lit l'en-tête GGUF du modèle (couches, têtes K/V par couche, dimensions des têtes, rang MLA, contexte maximal, fenêtre glissante)
et renvoie la RAM et la VRAM de l'appareil ; `memoireContexte` (`ia.ts`) multiplie par le type de cache choisi dans les réglages du modèle (f16 par défaut, q8_0, q4_0…).
Les tailles au-delà du maximum du modèle sont grisées. Le total modèle + contexte est comparé à la VRAM puis à la RAM. Estimation haute : les modèles à fenêtre glissante (Gemma 3)
et les tampons de calcul du moteur ne sont pas comptés.

La page Modèles règle, sous les détails techniques, le contexte par défaut de chaque modèle de texte (`contexte` de ses réglages, repris par les discussions laissées sur « Celle du modèle ») et affiche,
pour ce contexte, la mémoire prévue, où elle tient et une vitesse d'écriture estimée. `gabarit.rs` lit aussi la table des tenseurs : part des poids lue à chaque jeton
(experts `_exps` au prorata `expert_used_count / expert_count`, tables d'embeddings exclues sauf si elles servent de sortie) et part des experts. `estimerModele` (`ia.ts`) place
le débordement de la VRAM sur les experts d'abord (comme `--fit`) et divise les octets lus par des débits par défaut (`DEBITS` : 400 Go/s en VRAM, 50 Go/s en RAM),
puis recale sur la médiane des rapports mesuré / estimé des modèles déjà utilisés (dernière vitesse mesurée de chaque modèle, `vitesses` de l'index).

## Réglages de l'IA

Page « Réglages de l'IA » de l'espace (lien du panneau) : moteurs disponibles sur la plateforme (version active, version livrée, installation),
mise à jour de llama.cpp (Windows ; sur Android la note dit que le moteur suit les versions de l'app), nombre et taille des modèles,
délai de verrouillage, verrouillage et effacement de l'espace (discussions, images et vidéos ; modèles et moteurs gardés), et résumé de ce que fait l'IA locale.

## Modèles

Dossier `ia/modeles/texte` (GGUF), `ia/modeles/images` (fichier unique SD 1.5 ou SDXL en safetensors, GGUF ou ckpt) et `ia/modeles/videos` (voir « Vidéos »). Les modèles ne sont pas chiffrés.
- Hugging Face : recherche (`/api/models`, filtre `gguf` pour le texte, `text-to-image` pour les images, `text-to-video` et `image-to-video` pour les vidéos), liste des fichiers, téléchargement en `.partiel` puis renommage. Fichier nommé `<org>__<dépôt>--<fichier>`.
- Reprise : un téléchargement coupé (réseau, verrouillage, fermeture) garde son `.partiel` et l'`ETag` du serveur (`.etag`), puis repart avec `Range` et `If-Range` ; si le fichier a changé en ligne, il repart de zéro. Trente secondes sans rien recevoir comptent comme une coupure.
  La liste est dans l'index (`interrompus`) : l'app relance seule après une coupure du réseau, et montre « Reprendre » et « Abandonner » (`ia_hf_abandonner`, qui efface les morceaux) sinon. « Annuler » efface tout de suite.
- GGUF en plusieurs parties (`…-00001-of-0000N.gguf`) : une seule entrée dans la liste Hugging Face (taille totale) et sur l'appareil ; le téléchargement prend toutes les parties, la suppression aussi.
  llama.cpp ouvre les suivantes à partir de la première (même préfixe). Une partie absente est signalée ; retélécharger ne reprend que les parties manquantes.
- Compatibilité (modèles de texte, liste des fichiers d'un dépôt Hugging Face) : chaque fichier reçoit une étiquette (`materiel.rs`).
  « Moteur trop ancien » si l'architecture du dépôt (`gguf.architecture` de l'API) n'est pas une chaîne de `llama.dll` / `libllama.so` du moteur actif
  (nom précédé de `\0` ou `-`, suivi de `\0`) ; sinon la taille du fichier (+ 10 % et 1 Gio) est comparée à la plus grande carte graphique
  (`llama-server --list-devices`, gardé en mémoire par version du moteur ; registre de Windows sans moteur ; aucune sur Android) puis à la carte et la mémoire vive moins 4 Gio :
  « Tourne bien », « Tourne lentement » ou « Trop gros ». Moteur non installé : pas d'avis sur l'architecture.
- Import : fenêtre de choix de Windows, lien dur sinon copie, nommé `import--<fichier>`.
- Lecture des images : un fichier `mmproj` du même dépôt est utilisé comme projecteur ; sinon il se choisit dans les réglages de la discussion.

## Vidéos (Windows)

Page « Vidéos » de l'espace : le même `sd-server` que les images (aucun autre moteur, ni ComfyUI ni ROCm : le build Vulkan sert aussi les cartes AMD),
relancé avec les fichiers vidéo (`Genre::Videos`, dossier `ia/modeles/videos`, safetensors ou GGUF) et `--offload-to-cpu` : les poids restent en mémoire vive
et passent sur la carte graphique à la demande. Une seule génération à la fois, image ou vidéo.

- Commande `ia_video` (`crates/core/src/ia/mod.rs`) : `POST /sdcpp/v1/vid_gen` (travail asynchrone, échantillonneur Euler, VAE en tuiles, sortie WebM),
  suivi de `GET /sdcpp/v1/jobs/{id}` (étape et part de l'échantillonnage envoyées à l'app), `…/cancel` à l'arrêt. La vidéo est chiffrée dans le coffre (`video-…`).
- Limites vérifiées : côtés de 128 à 1920 multiples de 16, 241 images au plus, 1 à 100 étapes. Durée réglée en secondes, convertie en `4n + 1` images (`imagesVideo`).
- Familles préréglées (`FAMILLES_VIDEO` de `ia.ts`), téléchargeables en un clic avec leurs composants (VAE, encodeur UMT5-XXL Q5_K_M) :
  Wan 2.2 TI2V 5B (Q8_0, texte ou image de départ vers vidéo, 1280 × 704 à 24 images/s), Wan 2.2 T2V A14B et I2V A14B (Q4_K_S, modèles « bruit faible »
  et « bruit fort » passés en `--diffusion-model` et `--high-noise-diffusion-model`, 832 × 480 à 16 images/s). Un autre modèle vidéo est listé mais pas utilisable.
- Préréglage rapide : FastWan 2.2 TI2V 5B (`Green-Sky/FastWan2.2-TI2V-5B-FullAttn-GGUF`, Q8_0, mêmes VAE et encodeur que le TI2V 5B), 3 étapes LCM sans guidage
  avec les sigmas `1, 0.757, 0.522, 0` (`rapide` de la famille, envoyés en `sample_method` et `custom_sigmas` seulement si le nombre d'étapes n'a pas changé), 832 × 480 à 16 images/s.
- Pas de LoRA Lightning (4 étapes) pour les A14B : les fichiers T2V et I2V portent le même nom dans leur dépôt, ce que le nommage local (`<dépôt>--<fichier>`) ne distingue pas.
- Pas de LTX-2 : son encodeur de texte n'existe qu'en safetensors bf16 (environ 24 Go) et demande une conversion. Pas d'enchaînement de clips pour une vidéo longue.

## Données et code PIN

Le code PIN (6 à 12 chiffres) est choisi au premier accès. Clé dérivée par Argon2id (64 Mio, 3 passes) ; chaque donnée (index, discussions, images et vidéos générées)
est chiffrée en XChaCha20-Poly1305 avec son nom en données associées, dans `ia/donnees/<nom>.bin`. La clé n'existe qu'en mémoire, effacée au verrouillage
(bouton, ou délai sans activité : 10 minutes sur téléphone, une heure sur ordinateur, réglable jusqu'à la fermeture de l'app, `prefs.iaVerrou`). Clic, touche, molette et défilement comptent, une réponse ou un téléchargement en cours aussi. Une minute avant, la page prévient avec « Rester ». Code oublié : « Tout effacer » supprime les données chiffrées et garde les modèles.

Cache de chaque discussion : après chaque réponse, l'état du moteur (cache K/V et jetons déjà lus) est enregistré chiffré sous `cache-<id>`,
avec la signature du moteur (modèle, projecteur, attention flash, types du cache, options libres). Il est rechargé quand la discussion revient
dans un moteur qui ne l'a pas en mémoire (moteur relancé, 9 minutes sans demande, autre discussion entre-temps) et si la signature est la même ;
sinon la discussion est relue comme avant. Supprimer une discussion supprime son cache. Windows : emplacement 0 de llama-server
(`--slot-save-path ia/moteurs/emplacements`, `/slots/0?action=save|restore`) ; le fichier en clair n'existe que le temps de l'échange
avec le moteur et le dossier est vidé au déverrouillage. Les discussions passent l'une après l'autre dans cet emplacement. Pas de cache
pour une discussion avec images (refusé par llama-server). Android : `llama_state_seq_get_data` / `llama_state_seq_set_data`, rien en clair sur le disque.
Sessions de l'Atelier : pas de cache enregistré (le routeur de modèles choisit lui-même l'emplacement de chaque requête de Pi).

## Fichiers joints

Images (réduites à 1 536 px, envoyées au modèle s'il a un projecteur), PDF (texte extrait par pdf.js, pas d'OCR), Word `.docx`, texte et code. Le texte des fichiers est ajouté au message.

## Outils de la discussion

Chaque discussion choisit ses outils un par un, depuis le bouton « Ce que l'IA peut faire » de la zone de saisie :
recherche sur internet, lecture des pages trouvées, création d'images, retouche d'images, création de vidéos. Tous sont actifs par défaut. Seuls les outils cochés sont proposés au modèle,
avec la consigne et la description qui leur correspondent (`outilsActifs` de `ia.svelte.ts`, `outilImage`, `outilWeb` et `consigneImage` de `ia.ts`) ;
un appel hors de ce choix est ramené à ce qui est permis (création seule : aucune image source ; retouche seule : toujours sur la dernière image).
Le bouton image de la zone de saisie, qui crée l'image sans le modèle de texte, n'en dépend pas.
L'outil `creer_video` (`outilVideo` de `ia.ts`) n'est proposé que si un modèle de vidéos reconnu et ses composants sont présents ; il utilise le modèle choisi dans le panneau (le même que la page Vidéos) et ses réglages de format, durée et étapes.
Avec Wan 2.2 TI2V 5B, le modèle de texte choisit d'animer la dernière image (`modifier`) ; avec I2V A14B, la dernière image est toujours animée. Une image jointe au dernier message est toujours animée.

## Socle des discussions

Aide aux petits modèles, active par défaut (colonne › « Détails techniques » › « Aider les petits modèles », champ `socle` de `Conversation`, `undefined` = actif ; jamais pour un modèle SVG).
`discuter` et `compacter` de `ia.svelte.ts`, fonctions de `ia.ts` :
- Consigne de base (`consigneBase`) en tête du prompt système, avant celui de la discussion : date du jour (sans l'heure, pour garder le cache du début de la conversation), langue, réponse directe, Markdown, avouer ne pas savoir.
- Appel d'outil écrit dans le texte au lieu d'un appel natif (`<tool_call>…</tool_call>`, bloc ```` ```json ````, objet JSON seul avec `name` et `arguments` ou `parameters`) : changé en vrai appel s'il nomme un outil coché (`appelEcrit`).
- Répétition : quand la fin de la réponse est le même passage (40 à 400 caractères, avec au moins une lettre) quatre fois de suite (`repetition`), la génération est arrêtée et la réponse coupée après la première occurrence.
- Réflexion de plus de 16 000 caractères sans texte de réponse (`REFLEXION_MAX`, environ 4 000 jetons) : arrêtée, puis la demande est refaite sans réflexion (`enable_thinking: false`, sans effet si le gabarit du modèle l'ignore).
- Réponse vide sans outil : refaite une fois, avec une relance ajoutée au dernier message.
- Résumé : avant l'envoi, si le prompt estimé (3 caractères par jeton, 768 par image) dépasse 75 % du contexte (celui de la discussion, sinon celui du moteur chargé pour ce modèle), les messages depuis le dernier résumé
  sauf les 4 derniers (`MESSAGES_GARDES`) sont résumés par le modèle (sans réflexion, 1 024 jetons au plus, avec le résumé précédent). Le résumé est gardé dans la discussion (`resume`, chiffré),
  ajouté au prompt système, et les messages résumés ne sont plus envoyés ; une note le signale dans le fil. Un résumé qui couvre des messages supprimés (régénération) est ignoré.

## Recherche sur internet

Outil `rechercher_web` proposé au modèle de texte (Windows : `llama-server` gère les appels d'outils ; pas sur Android, dont le moteur en bibliothèque ne les gère pas),
choisi par discussion. À la première recherche, une confirmation demande l'accord ; il vaut jusqu'au verrouillage de l'espace IA ou la fermeture d'Estompe (`webAutorise` de `ia.svelte.ts`).
Un refus est renvoyé au modèle comme résultat de l'outil. Trois recherches au plus par réponse.

Commande `ia_web_chercher` (`crates/core/src/ia/web.rs`) : page HTML de DuckDuckGo (`html.duckduckgo.com`, sans clé ni compte), 8 résultats au plus sans publicités.
Sauf si la lecture des pages est décochée (`pages: false`), les 3 premières pages sont téléchargées (2 Mo et 10 s au plus, HTML ou texte), réduites à leur texte principal (`<article>`, sinon `<main>`, sans menus, scripts ni pieds de page)
et tronquées à 1 500 caractères ; les extraits des autres résultats à 300. Adresses locales ou privées refusées, redirections comprises (un nom de domaine qui pointe vers le réseau local n'est pas vérifié).
Les résultats sont numérotés à la suite sur toute la réponse ; la consigne demande au modèle de citer chaque information par son numéro entre crochets (`[2]`), sans écrire d'adresse ni de liste.
L'app (`citer` de `ia.ts`) change ces renvois en pastilles qui ouvrent la page, retire une section « Sources » écrite malgré tout par le modèle, et affiche sous la réponse les sources citées (numéro, titre, site).
Recherches et résultats sont gardés dans la discussion (chiffrée) et renvoyés au modèle comme appels d'outil.

## Atelier (Windows)

Sessions d’agent de code ou de rapport, ouvertes sur un dossier de projet. Le programme (Pi, Claude Code ou En équipe, `orchestre` dans le code) se choisit à la création, le modèle
dans la barre de saisie, avant ou pendant la session. Les réglages (bouton de l'en-tête) regroupent l'installation de Pi, l'état de Claude Code,
le contexte des modèles locaux, les clés des fournisseurs et les dossiers. La page dit quand des fichiers du dossier partent chez un fournisseur (modèle en ligne, Claude Code).

- **Pi** (`@earendil-works/pi-coding-agent`, version épinglée `PI_VERSION`) : Estompe télécharge Node.js (archive officielle, SHA-256 vérifié) dans `moteurs/`
  puis installe Pi avec son npm dans `atelier/pi-<version>/` (`--ignore-scripts`). Pi tourne en mode RPC (JSONL sur stdin/stdout) dans le dossier du projet,
  avec la configuration de l'utilisateur (`~/.pi/agent` : connexions, skills, extensions), qu'Estompe ne modifie pas.
  - **Modèles locaux** : tous les modèles de texte de la page Modèles sont servis par un llama-server en mode routeur (`--models-preset atelier/presets.ini`,
    `--models-max 1`, chargement à la demande, arrêt au repos après 10 min). Chaque modèle y reçoit son mmproj, le contexte de l'Atelier et ses réglages
    de moteur (couches GPU, experts MoE, `-ot`, cache K/V, attention flash, fils, lots ; `mlock`, `no-mmap` et les options libres ne passent pas par le routeur).
    Pi le voit comme son fournisseur `llama.cpp` (`LLAMA_BASE_URL` et `LLAMA_API_KEY`, clé tirée au lancement). Le routeur arrête les moteurs de la discussion et des images.
  - **Modèles en ligne** : les clés API des fournisseurs (Anthropic, OpenAI, Gemini, OpenRouter, Mistral, DeepSeek, Groq, xAI) sont gardées chiffrées
    dans le coffre (`atelier-cles`) et passées à Pi en variables d'environnement (`*_API_KEY` seulement). La liste des modèles vient de Pi lui-même
    (commande `atelier_modeles` : Pi lancé quelques secondes, `get_available_models`), connexions de Pi comprises.
  - Pi exécute ce qu'il veut dans le dossier, sans demander.
  - **Aider les petits modèles** (case de la barre de saisie à la création, cochée par défaut) : neuf extensions de [little-coder](https://github.com/itayinbarr/little-coder)
    (paquet `pi-little-coder`, version épinglée `RENFORT_VERSION`, installé avec Pi, liste `RENFORTS` de `atelier.rs`) passées en `--extension`, pour tous les modèles de la session :
    appels d'outils écrits en texte renvoyés vers les appels natifs (`output-parser`), réponses vides ou en boucle relancées (`quality-monitor`), réflexion plafonnée (`thinking-budget`),
    compaction dès 80 % du contexte pendant une longue suite d'outils (`context-watchdog`), lectures trop longues coupées (`read-guard`), lecture obligatoire avant modification (`read-guard-edit`),
    pas d'écrasement d'un fichier existant par `write` (`write-guard`), courtes fiches d'usage des outils ajoutées en fin de conversation (`skill-inject`, `knowledge-inject`).
    Le paquet vise Pi 0.83 : il est installé avec `--legacy-peer-deps` et ces neuf extensions sont vérifiées sur la version épinglée. Écartées : sous-agents, mode plan et recherche approfondie
    (ils relancent le lanceur de little-coder), navigateur (Playwright), mise à jour et extensions d'interface.
- **Claude Code** : la commande `claude` installée et connectée par l'utilisateur (son abonnement), lancée en `-p` avec `stream-json` en entrée et en sortie,
  `--model` (défaut, Opus, Sonnet, Haiku ; changé pendant la session par une requête `set_model`), en mode de permission `acceptEdits`, ou `bypassPermissions` si la session l'autorise.
- **En équipe** : Claude Code avec Opus comme chef de projet. Il ne code pas : il découpe le travail en très petites tâches et les fait faire par d'autres modèles.
  Une demande qui n'est pas du code (question, recherche, rapport), il la traite seul. Il faut Pi, Claude Code et un projet suivi par git.
  - **Rôles** (réglages de l'Atelier, section « En équipe ») : chaque modèle local reçoit un ou plusieurs rôles (écriture, relecture, vérification ; `dev`, `review`, `controle` dans le code) et un éditeur, deviné
    depuis le nom du GGUF (`editeurDepuis` de `atelier.ts`) et modifiable : un fine-tune de Qwen reste « Qwen ». Haiku (sous-agent `claude -p --model haiku`) est toujours
    disponible en dev. Il faut au moins un modèle par rôle et, pour chaque dev, un relecteur d'un autre éditeur (`problemeRoles`, `roles_valides` côté Rust).
  - **Branche** : la session travaille dans un worktree de la branche `atelier/<id>` du projet, créé depuis le `HEAD` du projet (`ia/atelier/orchestre/<id>/principal`) ;
    la base est gardée dans `base`. Le livrable est cette branche, avec ses commits : l'utilisateur la pousse et ouvre la PR lui-même.
  - **Outils** : un serveur MCP (stdio, `orchestre.mjs`, écrit dans `ia/atelier/` à chaque ouverture et lancé avec le Node d'Estompe) donne à Opus `modeles`, `developper`,
    `relire`, `corriger`, `controler` et `terminer`. Chaque tâche de dev a son worktree et sa branche `atelier/<id>-<tâche>` ; le dev (Pi en `-p` avec le modèle local, ou Haiku) y fait
    la tâche, qui est commitée. Les appels passent un par un (file d'attente), et chaque outil prend un lot de tâches : tous les devs, puis toutes les reviews, ce qui limite
    les changements de modèle du routeur (un seul modèle chargé). Une tâche dont la consigne et les fichiers listés dépassent 40 % du contexte (octets / 3) est refusée.
  - **Review** : un modèle local de rôle review, d'un autre éditeur que le dev (vérifié par l'outil), relit le diff avec les outils de lecture seulement et conclut par
    `VERDICT: OK` ou `VERDICT: A_CORRIGER`. `corriger` renvoie la tâche au même dev, au plus le nombre de tours réglé (2 par défaut) ; au-delà, Opus tranche.
  - **Intégration** : l'agent `integrateur` (Sonnet, passé par `--agents`) fusionne les branches relues, répare les jointures, commite et écrit un rapport pour Opus.
  - **Contrôle** : un modèle local de rôle contrôle lance build, lint et tests sur la branche de session commitée et rapporte les échecs (`ECHEC: …` ou `TOUT_PASSE`) ;
    ce qu'il a modifié est annulé ensuite. Chaque échec devient une petite tâche.
  - **Fin** : Opus fait sa code review du diff de la session et renvoie chaque problème en petite tâche dans le même circuit, puis `terminer` retire les worktrees
    et les branches de tâche fusionnées.
  - Opus montre son plan et attend la validation de l'utilisateur avant tout dev (consigne de `PROMPT_OPUS` dans `atelier.rs`). Claude Code reçoit `--allowedTools mcp__estompe Bash(git:*)`
    et `MCP_TOOL_TIMEOUT` à 4 h. Le serveur MCP reçoit l'adresse et la clé du routeur, aucune clé de fournisseur.
  - **Suivi** (bouton de l'en-tête, panneau ouvert par défaut au-dessus de 1180 px) : le serveur MCP tient `etat.json` à jour (statut de chaque tâche, activité en cours, appels et durée par modèle local,
    usage de Haiku lu dans son `--output-format json`, derniers contrôles), lu toutes les 2 s par `atelier_orchestre_etat` pendant que la session travaille.
- **Suivi des sessions Claude Code** (orchestrées ou non) : consommation de l'abonnement (fenêtres de 5 heures et de 7 jours, remise à zéro) lue dans les évènements `rate_limit_event`,
  mode de connexion (`apiKeySource` de l'évènement `init`), et usage par modèle (`modelUsage` de chaque `result`, compté par tour et additionné dans la session) :
  jetons écrits et lus, appels, coût au tarif public à titre indicatif.
- Les réponses des modèles (Atelier et discussions) passent par `renderDocument` de `lib/markdown.ts` : titres, tableaux et séparateurs en plus du Markdown des messages.

Aucun skill n'est fourni : l'utilisateur appelle les siens. Le fil de chaque session (messages, appels d'outils et résultats) est chiffré dans le coffre
(`atelier-<id>`, index `atelier`) ; l'identifiant de session du moteur permet de la reprendre (`--session` pour Pi, `--resume` pour Claude Code).
Le verrouillage arrête les sessions et le routeur.

## Code

- Rust : `apps/estompe/crates/core/src/ia/` (`coffre`, `moteur`, `modeles`, `materiel`, `bibliotheque` pour Android, `atelier`, commandes `ia_*` et `atelier_*`), import par la fenêtre de Windows dans `apps/estompe/windows/src-tauri/src/telechargements.rs`.
- Front : `web/estompe/src/sections/ia/`, pilote `platform.ia` (`apps/estompe/crates/core/ts/ia.ts`), espace déclaré dans `apps/estompe/windows/src/platform.ts` et `apps/estompe/android/src/platform.ts`.
