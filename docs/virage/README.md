# Virage

Appli GPS Android privée, sur le téléphone et dans Android Auto. Aucune publication publique sur le Play Store.

État : carte, position, recherche d'un lieu, choix du trajet, guidage vocal, alertes et lieux proches. L'affichage en
voiture n'est validé qu'après un essai sur l'écran d'une vraie voiture.

| Où | Quoi |
|---|---|
| `apps/virage/android` | application Kotlin native : écran du téléphone et service Android Auto |
| [`.github/workflows/virage-livraison.yml`](../../.github/workflows/virage-livraison.yml) | AAB et APK signés, lancé à la main |

## Fonctionnement

- **Carte** : MapLibre Native et le Plan IGN de la Géoplateforme (`data.geopf.fr`, sans clé), comme les Voyages d'Estompe ([`docs/escale`](../escale/README.md)).
  Les styles (dossier `assets`) viennent de celui d'Estompe, allégé pour la conduite, aux couleurs de plbls.fr le jour et prune la nuit : `node scripts/virage/styles.mjs` les produit, à relancer quand il change.
  Le téléphone et la voiture partagent `Carte.kt`.
- **Design** : celui de plbls.fr ([direction artistique](../estompe/direction-artistique.md)). Ses couleurs sont recopiées dans `res/values/colors.xml`
  et `res/values-night/colors.xml`, ses polices sont dans `res/font`, avec leurs licences dans `assets/licences`.
  Dans la voiture, Android Auto dessine lui-même les boutons et les panneaux : seuls la carte, le marqueur et la couleur principale sont à nous.
- **Voiture** : Android for Cars App Library, catégorie `NAVIGATION`, `NavigationTemplate`. La carte est une `MapView` posée dans une `Presentation`,
  sur un écran virtuel branché sur la `Surface` que fournit Android Auto.
- **Position** : service de localisation d'Android, sans Google Play Services. Elle n'est ni enregistrée ni écrite dans les logs.
- **Recherche** : géocodage de la Géoplateforme (adresses et lieux). Il reçoit le texte saisi et la position arrondie au centième de degré.
- **Trajets** : `POST /trajets` d'[Escale](../escale/README.md) (Valhalla, péages, carburant) donne le plus rapide et, s'il a un péage, le même sans
  péage. Le trajet choisi est tracé sur le téléphone et dans la voiture, puis oublié à l'arrêt.
- **Guidage** : `Guide.kt` place chaque position sur le tracé et décide quoi annoncer ; il ne dépend pas d'Android et se teste seul. Les consignes
  viennent de Valhalla. Après trois positions à plus de 45 m du tracé (ou deux fois l'imprécision du GPS), le trajet est recalculé, au plus toutes les 15 s. Le trajet
  s'arrête seul à l'arrivée.
- **Alertes** : pendant un trajet, `GET /alertes` d'Escale est relu toutes les 2 min (30 s après un échec) pour les 50 prochains kilomètres, ou
  autour de la voiture sans destination. `Alertes.kt` ne retient que celles du trajet et du bon sens, puis les annonce une seule fois, à 1500, 800 ou 400 m selon la
  vitesse ; les travaux et les voies fermées s'affichent sans voix. Sans destination, il regarde 800 m droit devant. Le téléphone montre un bandeau, la voiture
  une alerte Android Auto (un message court avant l'API 5). Le retard des bouchons s'ajoute à l'heure d'arrivée ; le trajet, lui, ne les contourne pas.
- **Zones de danger** : l'appli ne connaît que des tronçons, jamais une position précise ([Escale](../escale/README.md#alertes-routières)). Aucun contrôle routier n'est signalé.
- **Sans réseau** : la carte déjà chargée et les dernières alertes restent. À côté de l'attribution de la carte, l'appli indique « Alertes d'il y a N min », « Alertes incomplètes » si une source
  manque, ou « Alertes indisponibles ».
- **Lieux proches** : stations (par prix, pour le carburant choisi), parkings et bornes à moins de 15 km. En toucher un calcule le trajet.
- **Waze** : un bouton ouvre la destination dans Waze par son lien public. Aucune donnée n'en vient.
- **Voix** : synthèse vocale du téléphone, en français. GrapheneOS n'en fournit pas : installer un moteur de synthèse, sinon l'appli prévient et
  guide sans parler.
- **Connexion** : compte plbls.fr dans le navigateur (code et PKCE, client Keycloak `plbls-virage`), jamais dans la voiture, demandée au premier calcul de trajet. Le jeton de
  renouvellement est chiffré par une clé du Keystore Android. Le compte doit avoir la permission `escale:access`.
- **Service de trajet** : un service de premier plan garde la position écran éteint. Il démarre avec Android Auto ou par le bouton du téléphone, et s'arrête à la
  déconnexion, par le bouton ou par la notification.

## Compiler

JDK 17 au moins, SDK Android avec `platforms;android-37.0` et `build-tools;36.0.0`, variable `ANDROID_HOME`.

```sh
cd apps/virage/android
./gradlew lint testDebugUnitTest assembleDebug
./gradlew connectedDebugAndroidTest
```

La seconde commande demande un émulateur ou un téléphone, et le réseau. Elle rend l'écran de la voiture sur une surface simulée de 800 × 480 et
vérifie que la carte y est dessinée. L'image obtenue est dans `Android/data/fr.plbls.virage/files/voiture.png`.

Les adresses de Keycloak et d'Escale viennent de [`plbls.env`](../../plbls.env) au moment de la compilation ; les variables `KEYCLOAK_ISSUER` et
`ESCALE_PUBLIC_URL` les remplacent. La version de debug accepte le HTTP simple, pour un serveur local.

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

Le workflow `virage-livraison` produit ensuite `app-release.aab` (Google Play) et `app-release.apk` (téléphone seul). Le numéro de version Android est
celui de l'exécution, donc toujours croissant.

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

1. Ouvrir Virage une fois sur le téléphone et autoriser la position **précise**, puis les notifications.
2. Brancher le téléphone, ouvrir Android Auto et chercher Virage dans les applis.
3. Vérifier la carte, la position, le zoom, le déplacement de la carte et le recentrage.
4. Allumer les feux : la carte doit passer en sombre.

Puis en roulant, sans toucher l'écran : la carte suit la position, y compris écran du téléphone éteint. À la déconnexion, la notification « Trajet en cours » disparaît.

Si Virage n'apparaît pas, regarder Android Auto › Personnaliser le lanceur d'applications, puis la source d'installation :

```sh
adb shell pm list packages -i fr.plbls.virage
```

`installer=com.android.vending` est attendu. Si elle est correcte et que l'appli reste absente, l'étape s'arrête là : aucun contournement de la source d'installation.

## Limites

- Le Plan IGN couvre la France : hors des frontières, la carte est peu ou pas détaillée.
- Sans réseau, seule la partie déjà chargée de la carte reste affichée, et un trajet ne peut pas être recalculé.
- La limitation de vitesse n'est pas affichée ; ni favoris, ni lieux récents.
- Le Desktop Head Unit ne prouve pas que l'appli apparaît dans une voiture : il accepte aussi les sources inconnues.
