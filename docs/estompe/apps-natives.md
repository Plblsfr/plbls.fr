# Apps Windows, Mac, Linux, Android et iPhone

Le front de [`web/plbls`](../../web/plbls/README.md) dans une coque Tauri 2, ou Electron sous Linux. Seule l'app Android a aussi une version pour le [Play Store](#play-store).

| | Dossier | Fichier livré | Client Keycloak |
|---|---|---|---|
| Windows | `apps/estompe/windows` | installeur NSIS | `plbls-desktop` |
| Mac | `apps/estompe/macos`, avec le `src-tauri` de Windows | dmg universel, macOS 14 ou plus | `plbls-desktop` |
| Linux | `apps/estompe/linux` | AppImage x86_64, Arch et les autres | `plbls-desktop` |
| Android | `apps/estompe/android` | APK arm64, et AAB pour le Play Store | `plbls-android` |
| iPhone | aucun | la PWA : Safari › Partager › « Sur l'écran d'accueil » | |

Les adresses sont lues dans `plbls.env` **à la construction**. Une variable `VITE_…` de l'environnement l'emporte. Exception : sous Android, l'adresse d'Entracte est [saisie par chacun](../entracte/README.md#appli-android--un-lecteur-vide). L'origine de chaque app doit être dans les `*ALLOWED_ORIGINS` : `https://tauri.localhost`, et `tauri://localhost` pour le Mac et Linux.

```sh
just estompe-windows-dev                          # « Estompe Dev », à côté de l'app installée
apps/estompe/macos/scripts/release-macos.sh       # sur un Mac
node apps/estompe/linux/scripts/construire.mjs    # squashfs-tools, Rust, clang 21, libpipewire-0.3-dev, libva-dev, libglib2.0-dev
apps/estompe/android/scripts/release-android.sh   # JDK 17, SDK Android, NDK 28, cible Rust aarch64-linux-android
```

Essayer une branche sous Windows : [app-de-test.md](app-de-test.md).

## Connexion

```mermaid
sequenceDiagram
  participant A as App
  participant N as Navigateur du système
  participant K as Keycloak
  A->>N: ouvre la connexion (PKCE)
  N->>K: identifiants
  K->>A: code, par la redirection
  A->>K: échange le code
  K->>A: jetons
```

| | Redirection | Jeton de renouvellement |
|---|---|---|
| Windows | `http://127.0.0.1:<port>/callback` | Credential Manager |
| Mac | `http://127.0.0.1:<port>/callback` | trousseau |
| Linux | `http://127.0.0.1:<port>/callback` | trousseau du bureau (KWallet, GNOME Keyring) ; sans trousseau, en mémoire seulement |
| Android | `fr.plbls.estompe:/callback`, à accepter dans le client Keycloak | Keystore, côté Kotlin (`Session.kt`), jamais donné à la page |

- Le jeton d'accès reste en mémoire.
- Android peut recharger la page pendant la connexion : l'état est gardé 10 minutes et la page suivante finit l'échange.
- Une WebView Android sans `addWebMessageListener` garde le jeton dans la page, et les actions des notifications ne marchent pas.

## Mises à jour

```mermaid
flowchart TD
  L[PR de livraison fusionnée] --> I["Image web : /updates/, avec les apps et leurs JSON"]
  I --> V["L'app vérifie : après 15 s, toutes les 30 min, au retour devant"]
  V --> F{Mise à jour forcée ?}
  F -->|non| B[Bandeau, « Plus tard » possible]
  F -->|oui| E["Écran bloquant, après 2 min si la personne parle ou écrit"]
  B & E --> S{Signature ou SHA-256 valide ?}
  S -->|oui| O[Installation]
  S -->|non| R[Refusée]
```

| Fichier | Pour |
|---|---|
| `latest.json` | Windows, signature Tauri. Le Mac y figure aussi quand il a la même version, pour les apps d'avant `mac.json` |
| `mac.json` | Mac, signature Tauri. Sa version peut être plus ancienne : [cadence](ci.md#cadence) |
| `linux.json` | Linux, version et signature Tauri de `Plbls.AppImage` |
| `android.json` | Android, version et SHA-256 |
| `web.json` | web et PWA |

Forcer une mise à jour : [`docs/release.md`](../release.md#forcer-une-mise-à-jour).

### Clés à sauvegarder

**Perdues, plus aucune app installée ne peut se mettre à jour.**

| Clé | Fichier | Secrets de la CI |
|---|---|---|
| Windows, Mac et Linux | `~/.tauri/estompe.key` | `TAURI_SIGNING_PRIVATE_KEY` |
| Android | `~/.android/estompe.jks` | `ANDROID_KEYSTORE_B64`, `ANDROID_KEYSTORE_PASSWORD`, et la variable `ANDROID_APK=1` |

Créer celle d'Android, une seule fois :

```sh
keytool -genkeypair -keystore ~/.android/estompe.jks -alias estompe -keyalg RSA -keysize 2048 -validity 10000
```

## Windows

Pas de certificat : SmartScreen avertit. « Informations complémentaires », puis « Exécuter quand même ».

**Options de WebView2** (`webview2_options.rs`), posées avant toute fenêtre pour réduire la mémoire :

| Option | À savoir |
|---|---|
| `--disable-features=…` | une seule liste : seule la dernière compte. Elle reprend les trois de Tauri |
| `--renderer-process-limit=1`, `--disable-site-isolation-trials`, `--js-flags=--optimize-for-size` | économie de mémoire |
| `--disable-direct-composition`, `--disable-skia-graphite` | [écran sur une carte AMD seulement](../erreurs/curseur-fige-plein-ecran-amd.md) |
| `CalculateNativeWinOcclusion` | **ne pas la couper** : elle arrête le rendu quand un jeu recouvre l'app |

Paramètres › Débogage coupe les options d'économie au prochain démarrage, pour comparer.

**Mesurer** : Paramètres › Débogage › « Démarrer une session », suivre les scénarios, « Exporter les mesures ». Rien ne tourne hors session, rien n'est envoyé, l'export n'a ni message ni identifiant.

```sh
node apps/estompe/windows/scripts/synthese-mesures.mjs mesures/ --sortie synthese.md
```

## Mac

Essai sans compte Apple, donc signature ad hoc :

- Première ouverture : Réglages Système › Confidentialité et sécurité › « Ouvrir quand même ».
- Après une mise à jour, macOS peut redemander le micro, la caméra et le mot de passe du trousseau.
- L'app doit être dans Applications, pas ouverte depuis le dmg.
- Partage d'écran : même liste et même envoi que sur Windows (`screen_native.rs`), image par ScreenCaptureKit (`capture_mac.rs`), son par une captation Core Audio (`son_mac.rs`), d'où macOS 14.2 au moins. macOS demande d'autoriser l'enregistrement de l'écran, puis de relancer l'app, et celui du son au premier partage avec son. [Pourquoi pas le son de ScreenCaptureKit](../erreurs/mac-voix-dans-le-son-partage.md).
- Absents : fenêtre par-dessus les jeux, clips, IA locale, dictée sur l'appareil, jeu en cours, dossier de téléchargement.
- Seule la PR de livraison la compile. Les PR contrôlent son code Rust depuis Linux (`windows/ci/verifier.sh`).

## Linux

Electron et non Tauri : le moteur web de Tauri sous Linux (WebKitGTK) est livré sans WebRTC, donc sans vocal ni partage d'écran.

```mermaid
flowchart LR
  F["Front, `--mode linux`"] -->|"invoke, les mêmes commandes que Tauri"| P[preload.cjs]
  P --> M["main.mjs : connexion, trousseau, téléchargements, mise à jour"]
```

- Ouvrir `Plbls.AppImage` installe Plbls (`AppRun`), sans droits d'administrateur, puis le lance détaché du terminal. Le fichier peut ensuite être supprimé. Une version plus ancienne que celle installée ne la remplace pas.

  | Quoi | Où, sous `~/.local/share` |
  |---|---|
  | App décompressée | `plbls/app` |
  | Menu des applications | `applications/plbls.desktop` et `plbls-partage.desktop` (caché), icône dans `icons/hicolor` |

- Mise à jour : l'AppImage est téléchargée, sa signature vérifiée, puis elle remplace `plbls/app` et l'app redémarre. Pas de paquet pacman : il demanderait le mot de passe à chaque version.
- Désinstaller : clic droit sur Plbls dans le menu des applications.
- Elle demande GTK 3, NSS, CUPS et ALSA, présents sur un bureau courant (sur Arch : `gtk3 nss libcups alsa-lib`), et `fusermount3` (`fuse3`). Sans ce dernier : `APPIMAGE_EXTRACT_AND_RUN=1 ./Plbls.AppImage`.
- Partage d'écran (`capture.ts`) :

  | Bureau | Liste | Envoi |
  |---|---|---|
  | X11 | Plbls, par Electron | front |
  | KDE sous Wayland | Plbls, par `partage/` | `partage/` : KWin, PipeWire, puis participant `#screen` comme sur Windows |
  | Autre Wayland, ou refus de KWin | [celle du système](https://www.electronjs.org/docs/latest/api/desktop-capturer) (`xdg-desktop-portal`) | front |

- `partage/` parle à KWin par des protocoles réservés (`zkde_screencast_unstable_v1`, `org_kde_plasma_window_management`), qui peuvent changer avec KDE. KWin ne les ouvre qu'au programme désigné par `Exec` dans un `.desktop` qui les nomme : `AppRun` l'écrit à l'installation. Essai de bout en bout : `partage_recu_par_un_spectateur`, sous un KWin d'origine avec une carte graphique (ou le module `vgem`).
- Sans les espaces de noms utilisateur, `AppRun` démarre sans le bac à sable de Chromium.
- Sans trousseau, il faut se reconnecter à chaque lancement.
- Pas de barre du système : `Barre.svelte` reprend les boutons de Windows. La fenêtre se déplace par les en-têtes (`-webkit-app-region`), sauf quand un menu ou une fenêtre est ouvert. `Barre.svelte` va en dernier dans la page : une zone de déplacement placée après les boutons avalerait leurs clics.
- Fermer la fenêtre garde Plbls dans la zone de notification ; Ctrl+Q quitte.
- Absents : son du partage d'écran, touche pour parler hors de la fenêtre, fenêtre par-dessus les jeux, clips, IA locale, dictée sur l'appareil, jeu en cours.

## Android

- **Bouton retour** : ferme ce qui est ouvert, puis remonte l'historique, puis va à l'accueil, puis met l'app en arrière-plan (`retour.ts`).
- **Recevoir une photo** : « Ouvrir avec » et « Partager » (`Recues.kt`), vers une conversation ou Pellicule. Seules les adresses `content://` sont acceptées.
- **YouTube** : le lecteur se met en pause dès que l'app n'est plus visible, et reprend au retour (`pauseLecteurCache`). Google et YouTube refusent le son en arrière-plan. La fenêtre flottante reste permise : le lecteur y est visible.
- [Sauvegarde des photos](android-pellicule.md), [Android Auto](android-voiture.md), [émulateur](android-emulateur.md).

### Play Store

Chaque livraison joint `Estompe.aab` à la release. Même code et même clé que l'APK, avec deux différences imposées par [les règles de Google](https://support.google.com/googleplay/android-developer/answer/16559646) :

| | APK | AAB |
|---|---|---|
| Mise à jour | par l'app (`REQUEST_INSTALL_PACKAGES`) | par le Play Store, permission retirée |
| Moteurs de l'IA locale et de la dictée | téléchargés à la demande | dans l'app (`scripts/estompe/bibliotheques-android.mjs`) ; les modèles restent à télécharger |

`PLBLS_PLAY_STORE=1` à la construction choisit la version Play Store. Toute bibliothèque native ajoutée doit être alignée sur [16 Ko](https://developer.android.com/guide/practices/page-sizes).

Première publication, dans la [Play Console](https://play.google.com/console) :

1. Créer l'application, gratuite. Le nom de paquet `fr.plbls.estompe` est définitif.
2. **Avant le premier dépôt**, choisir `estompe.jks` comme [clé de signature](https://support.google.com/googleplay/android-developer/answer/9842756). Sinon l'APK installé et la version du Play Store ne peuvent pas se remplacer.
3. Tests internes : déposer `Estompe.aab`.
4. Remplir les déclarations : photos et vidéos (sauvegarde Pellicule), services au premier plan (vocal, lecture, mode conduite), sécurité des données, compte d'essai pour les examinateurs, avec l'adresse d'un serveur Entracte dont les films peuvent être montrés.

### Notifications push

1. Créer un projet Firebase et y ajouter l'app `fr.plbls.estompe`.
2. Mettre `google-services.json` dans `apps/estompe/android/src-tauri/gen/android/app/`. En CI : secret `GOOGLE_SERVICES_JSON_B64`. Sans lui, l'APK se construit sans push.
3. Mettre la clé du compte de service, en base64, dans `FCM_SERVICE_ACCOUNT` (secret `commun` de Vault).
4. Activer dans Paramètres › « Notifications push ».

Google voit passer le titre et le texte de ces notifications.
