# Virage

Appli GPS Android privée, sur le téléphone et dans Android Auto. Code : [`apps/virage/android`](../../apps/virage/android). Pas de publication publique sur le Play Store.

```mermaid
flowchart LR
  T[Téléphone] -->|trajets, alertes, météo, magasins| E[escale-api]
  T -->|adresses et fond de carte| I[Géoplateforme IGN]
  T -->|connexion| K[Keycloak]
  T -->|résumés, avec accord| E
  E --> S[Sablier]
  E --> V[Valhalla et données publiques]
  T <--> A[Écran de la voiture, Android Auto]
```

## Un trajet

```mermaid
flowchart TD
  D[Destination] --> C[Escale calcule : temps, péage, carburant]
  C -->|pas de réponse en 8 s| L[Le téléphone calcule avec les routes gardées]
  C --> G[Guidage]
  L --> G
  G -->|hors du tracé| R[Recalcul : serveur 1,5 s, puis téléphone]
  R --> G
  G -->|plus de position| P[Position estimée sur le tracé, 3 min au plus]
  P --> G
  G -->|bouchon ou fermeture| Q[Détour proposé, jamais imposé]
  Q --> G
  G --> F[Arrivée, puis « Se garer »]
```

## Règles à garder

**Vie privée**

- Aucune position n'est écrite ni journalisée, sauf avec « Garder les positions », éteint par défaut. Un tel journal montre où la voiture est passée : jamais dans une issue ni une PR.
- Les statistiques demandent un accord et ne contiennent aucun lieu.
- Lieux gardés et derniers trajets restent sur le téléphone, sans sauvegarde Android.

**Conduite**

- Rien ne change sans accord : ni détour, ni départ demandé par une autre appli.
- Les zones de danger sont des tronçons, jamais une position précise. Les contrôles routiers ne sont pas signalés.
- Une donnée absente est dite (« Bouchons inconnus », « GPS perdu »), jamais devinée. Le panneau de la route fait foi.
- Android Auto dessine ses boutons et ses panneaux. Seuls la carte, le marqueur et la couleur principale sont à nous.
- Une carte à l'arrêt ne se redessine pas : `CadenceTest` compte les images.

**Interface**

- Deux thèmes de plbls.fr : « Papier » le jour, « Nuit » la nuit. Contraste vérifié par `CouleursTest`, icônes par `SignesTest`.
- Apostrophes courbes et espaces insécables dans `strings.xml`, vérifiées par `MotsTest`. Pas de point après une phrase seule, sauf pour la voix.
- L'appli tutoie. `tutoyer` réécrit les phrases de Valhalla.

## Où regarder

| Sujet | Fichiers |
|---|---|
| Écrans | `EcranTelephone.kt`, `EcranVoiture.kt`, `EcranParametres.kt`, `EcranStatistiques.kt` |
| Carte, cadrage, flèche | `Carte.kt`, `Cadrage.kt`, `Fleche.kt`, `Modele.kt` |
| Guidage, sans dépendance à Android | `Guide.kt`, `Circulation.kt`, `Detour.kt`, `Limitation.kt`, `Alertes.kt` |
| Voix | `Voix.kt`, `FileVocale.kt` |
| Recherche et lieux | `Recherche.kt`, `Lieux.kt`, `Carnet.kt`, `Demande.kt` |
| Sans réseau | `HorsLigne.kt` (carte), `Secours.kt` (calcul) |
| Connexion | `Session.kt`, `Jetons.kt` |
| Service en arrière-plan | `ServiceTrajet.kt`, `ServiceVoiture.kt` |
| Journal et statistiques | `Journal.kt`, `Roulage.kt`, `Statistiques.kt` |

Les seuils (distances, délais, vitesses) sont dans ces fichiers, avec leurs tests.

## Fichiers produits

| Fichier | Commande |
|---|---|
| Styles de carte (`assets`) | `node scripts/virage/styles.mjs` |
| Voiture en 3D (`assets/voiture.glb`) | `node scripts/virage/voiture.mjs` |
| Lettres de la carte (`assets/polices`) | `fonttools varLib.instancer res/font/instrument_variable.ttf wdth=100 wght=500` (600 pour SemiBold), puis `build-glyphs` de `fontnik`, plages `0-255`, `256-511`, `8192-8447` |

## Rejouer un trajet

Paramètres › Journal des trajets enregistre les 20 dernières conduites dans un fichier. Un test refait l'ordre des messages, et le guidage si les positions y sont :

```sh
VIRAGE_JOURNAL=/chemin/virage-journal.txt ./gradlew testDebugUnitTest --rerun --tests '*JournalTest*'
```

## Compiler

JDK 17 au moins, `ANDROID_HOME`, et le SDK avec `platforms;android-37.0`, `build-tools;36.0.0` et `ndk;28.2.13676358` (il réduit le moteur Valhalla de 133 à 8 Mo).

```sh
cd apps/virage/android
./gradlew lint testDebugUnitTest assembleDebug
./gradlew connectedDebugAndroidTest   # émulateur ou téléphone, et réseau
```

- Sur un émulateur, placer d'abord le GPS à Brest : `adb emu geo fix -4.479738 48.407814`.
- Les adresses viennent de [`plbls.env`](../../plbls.env) à la compilation. La version de debug accepte le HTTP simple.
- La CI lance l'essai sur émulateur à la livraison seulement (`ci/essayer.sh`). S'il est seul en cause, relancer le job.

## Droits et serveur

Les routes de Virage sont servies par `escale-api`, qui a déjà Valhalla et les imports : déployer Virage revient à déployer Escale. Les droits sont ceux d'une
application à part, `virage`, chez aegis. À faire une fois, avant le déploiement :

1. Créer `secret/virage` dans Vault avec `AEGIS_TOKEN_VIRAGE` (`openssl rand -hex 32`).
2. Ajouter aux variables de la stack la partie `virage` de [`deploy/applis/.env.example`](../../deploy/applis/.env.example).
3. Déployer aegis et `escale-api` : la permission apparaît dans Administration › accès au premier manifeste.
4. Donner `virage:access` aux comptes voulus.

## Client Keycloak

À créer une fois dans le realm de production, comme `plbls-android` :

1. Clients › Create client : OpenID Connect, Client ID `plbls-virage`.
2. Client authentication désactivée, Standard flow seul.
3. Valid redirect URIs : `fr.plbls.virage:/callback`.
4. Advanced › Proof Key for Code Exchange Code Challenge Method : `S256`.
5. Client scopes : `plbls-api` en Default.

## Signer

La clé reste hors du dépôt. À créer une seule fois, puis à sauvegarder : sans elle, un APK déjà installé ne peut plus être mis à jour.

```sh
keytool -genkeypair -keystore virage.jks -storetype PKCS12 -alias virage -keyalg RSA -keysize 4096 -validity 10000
```

Dans GitHub, environnement `livraison`, deux secrets :

- `VIRAGE_KEYSTORE_B64` : résultat de `base64 -w0 virage.jks` ;
- `VIRAGE_KEYSTORE_PASSWORD` : mot de passe choisi à la création.

## Livrer une version

La CI construit et signe tout quand la PR de livraison (`develop` vers `main`) est ouverte, puis joint `Virage.aab` (Google Play) et `Virage.apk` (téléphone seul) à la release.

| Numéro | D'où il vient |
|---|---|
| version affichée | [`.version`](../../.version), montée par la CI |
| `versionCode`, toujours plus grand pour Google Play | numéro d'exécution du workflow `livraison` |

En local : `VIRAGE_KEYSTORE=/chemin/virage.jks VIRAGE_KEYSTORE_PASSWORD=… ./gradlew bundleRelease assembleRelease -PversionCode=2`.

## Installer pour Android Auto

Android Auto n'affiche dans une voiture que les applis de navigation installées par le Play Store. L'APK installé à la main sert donc au téléphone seul.

### Test interne (recommandé)

1. [Play Console](https://play.google.com/console) : créer l'application Virage (application, gratuite).
2. Tester et publier › Tests › Tests internes : créer une version et y déposer `app-release.aab`.
   Avant ce premier dépôt, choisir `virage.jks` comme [clé de signature d'application](https://support.google.com/googleplay/android-developer/answer/9842756) :
   sinon Google en crée une autre, et l'APK et la version du Play Store ne peuvent plus se remplacer sans désinstaller.
3. Onglet Testeurs : ajouter à une liste l'adresse du compte Google utilisé sur le téléphone, puis copier le lien d'invitation.
4. Sur le téléphone, ouvrir le lien, accepter, puis installer depuis le Play Store.
5. Mettre ce lien dans `VIRAGE_INVITATION_URL` ([`plbls.env`](../../plbls.env) ou variables de la stack) et redéployer `escale-api` : plbls.fr le montre alors dans
   Paramètres › Application aux comptes `virage:access`, en bouton sur Android et en QR code ailleurs (`GET /virage/invitation`). Le lien n'inscrit pas la personne comme testeur : l'étape 3 reste à faire pour chacune.

### Partage interne d'application (essai rapide)

1. Déposer l'AAB ou l'APK sur <https://play.google.com/console/internal-app-sharing/>.
2. Sur le téléphone : Play Store › Paramètres › À propos, toucher 7 fois la version du Play Store, puis activer le partage interne.
3. Ouvrir le lien et installer. Le lien expire après 60 jours.

### GrapheneOS

1. Installer Google Play en bac à sable et Android Auto depuis l'App Store de GrapheneOS.
2. Paramètres › Applications › Sandboxed Google Play › Android Auto : accorder les autorisations pour l'usage filaire (ou sans fil).
3. Installer Virage par le Play Store, avec le compte testeur.

## Essai en voiture

À l'arrêt :

1. Ouvrir Virage une fois sur le téléphone, se connecter et autoriser la position **précise** ; Android demande les notifications au premier trajet.
2. Brancher le téléphone, ouvrir Android Auto et chercher Virage dans les applis.
3. Vérifier la carte, la position, le zoom, le déplacement de la carte et le recentrage. Toucher la carte sans l'avoir déplacée doit seulement rendre les boutons.
4. Allumer les feux : la carte doit passer en sombre.

Puis en roulant, sans toucher l'écran : la carte suit la position, y compris écran du téléphone éteint. À la déconnexion, la notification « Trajet en cours » disparaît.

Si Virage n'apparaît pas, regarder Android Auto › Personnaliser le lanceur d'applications, puis la source d'installation :

```sh
adb shell pm list packages -i fr.plbls.virage
```

`installer=com.android.vending` est attendu. Si elle est correcte et que l'appli reste absente, l'étape s'arrête là : aucun contournement de la source d'installation.
## Limites

- Le Plan IGN couvre la France : la carte est pauvre ailleurs.
- Sans réseau, le recalcul ignore bouchons, fermetures et péages. Loin du trajet prévu, il échoue.
- Les bouchons viennent de Bison Futé : routes nationales et autoroutes sans péage seulement.
- Dans une voiture dont Android Auto est antérieur à l'API 5, les alertes n'ont que la voix et l'étiquette.
- « Musique en cours » peut faire refuser une publication publique ([règle NF-2](https://developer.android.com/docs/quality-guidelines/car-app-quality)).
- Le Desktop Head Unit ne prouve rien pour une vraie voiture : il accepte aussi les sources inconnues.
