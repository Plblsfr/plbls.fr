# Virage

Appli GPS Android privée, sur le téléphone et dans Android Auto. Aucune publication publique sur le Play Store.

État : carte, position, recherche d'un lieu, choix du trajet, guidage vocal, limitation de vitesse, alertes, détour, favoris, lieux proches et paramètres. L'affichage en
voiture n'est validé qu'après un essai sur l'écran d'une vraie voiture.

| Où | Quoi |
|---|---|
| `apps/virage/android` | application Kotlin native : écran du téléphone et service Android Auto |
| [`.github/workflows/_virage.yml`](../../.github/workflows/_virage.yml) | AAB et APK signés, construits sur la PR de version et repris par le tag `virage-v*` |

## Fonctionnement

- **Carte** : MapLibre Native et le Plan IGN de la Géoplateforme (`data.geopf.fr`, sans clé), comme les Voyages d'Estompe ([`docs/escale`](../escale/README.md)).
  Les styles (dossier `assets`) viennent de celui d'Estompe, allégé pour la conduite, aux couleurs de plbls.fr le jour et prune la nuit : `node scripts/virage/styles.mjs` les produit, à relancer quand il change.
  Le téléphone et la voiture partagent `Carte.kt`.
  Les textes de la carte sont en Instrument Sans, embarquée dans `assets/polices` en fichiers de glyphes MapLibre (`<police>/<plage>.pbf`), pour s'afficher aussi sans réseau. Pour les refaire :
  `fonttools varLib.instancer res/font/instrument_variable.ttf wdth=100 wght=500` (600 pour SemiBold), puis `build-glyphs` du paquet npm `fontnik`, en gardant les plages `0-255`, `256-511` et `8192-8447`.
  Les cartouches des numéros de routes sont dessinés par `Carte.kt`.
- **Textes** : dans `strings.xml`, apostrophe courbe (’), espace insécable (`\u00a0`) avant `:`, `;`, `!`, `?`, `»`, après `«` et entre un nombre et son unité, espace fine (`\u202f`) dans les milliers, pas de point après une phrase seule,
  sauf dans les textes lus par la voix (`…_voix`). `MotsTest.kt` le vérifie. `prononcer` (`Voix.kt`) remet des espaces ordinaires avant de lire un texte à voix haute.
- **Design** : celui de plbls.fr ([direction artistique](../estompe/direction-artistique.md)). Virage n'en utilise que deux thèmes, « Papier » le jour et « Nuit » la nuit. Ses couleurs sont recopiées dans `res/values/colors.xml`
  et `res/values-night/colors.xml`, ses polices sont dans `res/font`, avec leurs licences dans `assets/licences`.
  Android, contrairement à un navigateur, ne choisit pas la coupe de Bricolage Grotesque selon la taille du texte : `bricolage.xml` fixe `opsz` à 20, sans quoi tout prend la coupe d'affiche, plus serrée.
  `papier` est le fond des pages, `panneau` celui du panneau du bas, `surface` celui de tout ce qui flotte sur la carte, avec un contour (`filet.xml`). Le rose est réservé à ce qui est choisi (trajet, consigne, option),
  `rouge` est le seul rouge. Deux rayons : 28 dp pour ce qui flotte, 20 dp pour les cartes. `CouleursTest.kt` refuse un texte dont le contraste passe sous 4,5.
  Les icônes ont une grille de 24 et un trait de 2, sauf les flèches de guidage ; `SignesTest.kt` le vérifie.
  Sur le téléphone, six tailles de texte (13, 15, 17, 20, 28 et 42 sp), des chiffres de même largeur partout où ils changent, et 12 dp autour de ce qui flotte sur la carte ; le loup ne se montre qu'à l'accueil et à l'arrivée.
  Dans la voiture, Android Auto dessine lui-même les boutons et les panneaux : seuls la carte, le marqueur et la couleur principale sont à nous.
  Tout ce que Virage pose sur cette carte (rue, musique, compteur, étiquettes) est du même gris foncé (`bandeau`), jour et nuit, proche de celui d'Android Auto : `Habit` dans `Cadran.kt` choisit les couleurs selon l'écran, pas selon le mode.
- **Mouvement** (`Mouvement.kt`) : 160 ms pour une couleur, 280 ms pour un panneau, une alerte ou une consigne, 700 ms pour le tracé du trajet, qui se dessine en même temps que le surligneur, une fois à l'ouverture du choix et une fois par changement.
  Rien ne bouge en continu, rien n'anime une taille, et tout s'affiche d'un coup quand Android a les animations éteintes.
- **Voiture** : Android for Cars App Library, catégorie `NAVIGATION`, `NavigationTemplate`. La carte est une `MapView` posée dans une `Presentation`,
  sur un écran virtuel branché sur la `Surface` que fournit Android Auto.
- **Position** : service de localisation d'Android, sans Google Play Services. Elle n'est ni enregistrée ni écrite dans les logs, sauf dans le journal des trajets avec le réglage « Garder les positions ». Un trajet, une étape ou une recherche de lieux proches partent d'une position de moins de 30 s ;
  sinon l'appli en attend une 10 s, puis prend la dernière reçue depuis son ouverture, ou affiche « Position en attente ».
- **Position « Approximative »** : le guidage demande la position exacte (`positionAutorisee()`). Si Android n'a donné que l'approximative (`positionApproximative()`), l'accueil dit « Il manque ta position exacte » et rouvre la demande.
  Quand Android n'affiche plus la demande, le bouton ouvre les réglages du téléphone.
- **GPS perdu** : sans position depuis 3 s (10 s à l'arrêt), l'étiquette au-dessus du compteur dit « GPS perdu », la vitesse devient « – » et la flèche pâlit. Pendant un trajet, le téléphone le dit sous la consigne plutôt que sur l'étiquette (« GPS perdu, position estimée »), la notification aussi, la distance passe en gris avec « Environ », et la voiture avance sur le tracé à sa
  dernière vitesse, 3 min au plus, et les consignes continuent. Dans la voiture, la consigne elle-même dit alors « GPS perdu, position estimée » et « Dans environ 800 m, Rue de la Gare », sans les voies. Cette estimation ne lance ni recalcul, ni détour, ni arrivée (elle s'arrête à 100 m du but), et n'avance pas une voiture qui était à l'arrêt.
- **Recherche** (`Recherche.kt`) : les adresses viennent du géocodage de la Géoplateforme, interrogé dans le département de la voiture puis partout, avec le texte saisi et la position arrondie au
  centième de degré. Les magasins et services, que l'IGN connaît mal, viennent d'OpenStreetMap par [`GET /recherche`](../escale/README.md#recherche-de-magasins) d'Escale : il faut être connecté.
  Les résultats sont ceux à moins de 30 km, sinon 100 km, sinon toute la France, du plus proche au plus loin. Un lieu lointain s'affiche quand la recherche le précise : nom exact d'une commune (« Lyon ») ou
  ville ajoutée (« Super U Rennes »). Si Escale ne répond pas, les adresses proches ou précises restent, et l'appli dit que la recherche est impossible plutôt que d'en montrer un lointain.
  Si la Géoplateforme ne répond pas, les magasins trouvés restent. Chaque service a 6 s pour répondre. Un numéro suivi d'un mot de rue (« 12 rue de Brest ») ou de « bis » est une adresse, sans recherche de magasins ;
  les autres (« 5 à sec », « 4 Murs ») sont cherchés des deux côtés, et seuls les lieux dont le nom porte ce nombre sont retenus.
  Quand le numéro demandé est inconnu, le résultat le dit : le point est alors au milieu de la rue.
  La page propose les raccourcis et les derniers trajets avant toute saisie, et des lignes d'attente après une demi-seconde sans réponse. Une recherche impossible dit pourquoi (`expliquer()` dans `Depart.kt` : téléphone hors ligne, service
  qui ne répond pas, connexion expirée) et propose « Réessayer » ou « Se connecter ». L'icône d'un résultat suit sa sorte (`Sorte` dans `Lieux.kt`).
- **« Où aller » dans la voiture** : la voiture limite le nombre de lignes (souvent 6), et le dernier lieu garde toujours sa place. D'abord les choix en attente (« Autre trajet », le point touché sur la carte, « Reprendre vers … »), puis Maison, Travail et
  Favoris : une ligne chacun, absente si rien n'est réglé, qui ouvre la liste quand il y a plusieurs lieux. Sans trajet en cours, Carburant et Recharge cherchent à moins de 15 km.
- **Trajet demandé par une autre appli** (`Demande.kt`) : Virage s'ouvre sur les adresses `geo:` et sur la demande de navigation d'Android, au téléphone comme dans la voiture (contacts, agenda, Assistant : « navigue vers … avec Virage »). Des
  coordonnées mènent au choix du trajet, un texte lance la recherche, et la voiture passe seule au choix quand elle ne trouve qu'un lieu. Le trajet ne démarre jamais sans un appui. Le mode de transport, les options d'évitement et l'ajout d'une étape
  contenus dans la demande sont ignorés. Sans connexion ou sans position autorisée, la voiture montre d'abord ce qui manque et la demande est perdue.
- **Point sur la carte** : un appui long sur le téléphone, ou une touche dans la voiture (Android Auto récent, sans trajet en cours, avec confirmation), choisit la
  destination. Dans la voiture, une touche ne compte qu'une fois la carte déplacée au doigt, ou avec la main là où la voiture en montre une : tant que la carte suit la voiture, elle ne fait que rendre les boutons. Le point reste marqué et en
  haut de « Où aller » jusqu'à « Ignorer », au recentrage ou au départ d'un trajet. Le point touché est gardé tel quel ; la Géoplateforme le reçoit pour donner l'adresse voisine, à 100 m au plus. Un drapeau marque la destination exacte,
  alors que le tracé s'arrête à la route la plus proche.
- **Trajets** : `POST /trajets` d'[Escale](../escale/README.md) (Valhalla, péages, carburant) donne le plus rapide et, s'il a un péage, le même sans
  péage ou sans bouchon. Chaque trajet donne sa durée, son heure d'arrivée et un seul total, péage et carburant, puis le détail, dont le nombre de zones radar traversées (inconnu, donc absent, quand le téléphone calcule seul). Sur le téléphone, la durée vient d'abord,
  un trait à gauche reprend la couleur du tracé sur la carte et un coup de surligneur rose marque le trajet choisi ; les deux tracés portent sur la carte ce qui les sépare (« + 1 h 21, − 8 € ») et se choisissent au doigt (`Etiquettes.kt`) ; pendant le calcul, la carte montre déjà la destination. Dans la voiture, l'écran de choix donne
  aussi l'heure, le total et le détail de chaque trajet, le conseillé en premier, et montre les tracés et leur écart sur la carte à côté de la liste (Android Auto récent, API 7). Escale ne vérifie les bouchons que sur 200 km : au-delà, le trajet dit « Bouchons inconnus après 200 km ». En route, le bouton de recherche du téléphone et « Où aller » dans la voiture changent de destination ; le trajet en cours continue jusqu'au choix.
- **Chercher en roulant** : sur le téléphone, la recherche, les stations et le choix du trajet laissent en haut une consigne réduite (flèche, distance, rue), le compteur, les alertes et la proposition de détour. La recherche s'ouvre alors en demi-page, avec les raccourcis,
  et le clavier attend un appui dans le champ tant que la voiture avance. Quand le clavier laisse moins de 400 dp, sur un petit écran ou à l'horizontale, l'alerte s'efface pendant la saisie, et le compteur aussi en hauteur.
- **Départ sur un réseau faible** : le serveur a 8 s pour répondre, car lui seul donne les prix et les bouchons. Ensuite, le téléphone calcule aussi, s'il a gardé les routes, et la première réponse est prise. Un refus du serveur
  (accès, hors de France, aucun trajet) reste un refus.
- **Reprendre un trajet** : débrancher la voiture arrête le guidage, mais la destination, l'étape qui reste et les préférences du trajet sont gardées sur le téléphone seul (`Carnet.kt`), pour la durée du trajet plus 4 h. Le
  téléphone montre alors « Reprendre vers … », et la voiture le propose au rebranchement (Android Auto récent) et en haut de « Où aller ». Après un arrêt voulu, la reprise reste proposée 10 min, sans jamais repartir seule. Elle est oubliée à l'arrivée, ou à moins de 300 m
  du but, par « Ignorer » dans la voiture, et par « Tout effacer » dans les derniers trajets.
- **Arrivée** : le guidage terminé, le drapeau reste sur la carte et le téléphone propose « Se garer » (les parkings autour), jusqu'au prochain départ ou à 1 km de là.
- **Guidage** : `Guide.kt` place chaque position sur le tracé et décide quoi annoncer ; il ne dépend pas d'Android et se teste seul. Les consignes
  viennent de Valhalla. Après deux positions à plus de 45 m du tracé (ou deux fois l'imprécision du GPS), ou à plus de 20 m si la voiture roule dans une autre
  direction que lui, le trajet est recalculé, au plus toutes les 8 s. Le serveur a 1,5 s pour répondre ; ensuite, le trajet calculé sur le téléphone est pris s'il existe,
  et l'étiquette au-dessus du compteur dit « Bouchons inconnus ». La réponse du serveur le remplace si elle arrive après et passe par la voiture ; quand les deux trajets sont le même, seuls les bouchons sont repris, pour ne pas redire la consigne.
  - **Demi-tour** : trois positions de suite à plus de 120° du tracé, à plus de 7 km/h, lancent aussi un recalcul.
  - **Sortie ratée** : dans les 300 m après une bretelle ou une fourche, 20 m suffisent si la voiture s'éloigne encore du tracé. La voix n'y dit aucun dépassement de vitesse, car la limite peut être celle de l'autre route.
  - **Loin de toute route** (parking, chemin) : quand un nouveau trajet n'y change rien, les recalculs s'espacent jusqu'à 30 s et le téléphone affiche « Rejoins la route tracée », avec une flèche tournée vers elle. Une voiture qui n'a pas bougé de 30 m n'en demande pas d'autre.
  - **GPS imprécis** (plus de 50 m) : la voiture n'avance sur le tracé que de ce que sa vitesse permet, et ne recule pas.
  - **Arrivée** : à moins de 30 m du bout, à moins de 100 m après 2 min à l'arrêt, ou à moins de 300 m après 5 min (voiture garée un peu plus loin). Une étape est oubliée à moins de 150 m, ou 1 km après l'avoir dépassée sur le trajet.
- **Ronds-points** : le panneau donne le numéro de la sortie et la rue qu'elle prend, avec un dessin où la branche à prendre est à sa vraie place, calculée sur le tracé, et où le numéro est écrit au centre. Le numéro vient de Valhalla, qui compte les
  sorties selon le sens de circulation du pays : ses tuiles doivent être construites avec les frontières (`build_admins`), sinon il est faux. « Quittez le rond-point » est dit 25 m avant la sortie, et pas du tout si l'entrée est à moins de 50 m.
- **Sorties d'autoroute et voies** : le panneau écrit « Sortie 12, Lyon » quand OpenStreetMap connaît le numéro. À moins de 2 km d'une bretelle ou d'une fourche, 400 m ailleurs, une rangée de flèches montre les voies,
  celles à prendre en clair et les autres pâles. Elle vient de `turn:lanes` d'OpenStreetMap et n'apparaît que si Valhalla sait quelle voie prendre. Le serveur et le téléphone donnent la même chose. La voix dit le numéro de sortie, pas la voie.
- **Cadrage** (`Cadrage.kt`), sur le téléphone et dans la voiture : la voiture est en bas de la partie libre de l'écran et s'écarte du côté opposé au virage ; la vue recule si besoin, pour que la route reste visible jusqu'à la prochaine
  manœuvre, hors du panneau, et se resserre à son approche. Elle montre 22 s de route au plus, entre 500 m et 900 m : 800 m à 130 km/h. Zoomer à la main suspend ce cadrage jusqu'au bouton de recentrage.
- **Guidage sur le téléphone** : la carte garde l'écran, entre la consigne en haut et une barre arrondie en bas (heure d'arrivée, durée, distance). Un appui ouvre la barre : bouchons, étape avec son heure et sa croix, « Chercher »,
  « Carburant », « Arrêter ». Elle se referme d'elle-même au bout de 10 s, plus tard si les réglages d'accessibilité d'Android le demandent. Une seule bande suit la consigne : l'alerte, sinon le GPS perdu, sinon le détour, sinon la manœuvre d'après.
  « Recentrer » n'apparaît que si la carte a été déplacée ou zoomée.
- **Téléphone à l'horizontale** : la consigne et la barre sont dans une colonne à gauche, la carte à droite.
- **Tracé** : il s'élargit avec le zoom pour couvrir la route, et la partie déjà faite devient un trait gris deux fois plus fin, comme les trajets non choisis. La nuit, les routes s'assombrissent de moitié dès qu'un trajet est
  affiché (`attenuerLesRoutes` dans `Carte.kt`), pour qu'il ressorte sur les autoroutes. Le gris avance avec la flèche, image par image : seul le dernier bout de route (quelques dizaines de mètres)
  est alors redessiné, et rien à l'arrêt. `CadenceTest` mesure l'écart entre les deux.
- **Flèche** : tant que la voiture suit le trajet, la flèche est posée sur le tracé et avancée d'une seconde, le temps que la carte s'anime. Hors du trajet, elle montre la position du GPS.
- **Chauffe** : en suivant la voiture, la carte est redessinée environ 30 fois par seconde, quelle que soit la fréquence de l'écran, et pas du tout tant que la voiture est à l'arrêt. La page du téléphone ne se remet en page que si quelque chose change (`EcranTelephoneTest`). L'écran du téléphone reste allumé pendant un
  trajet, sauf si la voiture affiche déjà la carte. `CadenceTest` compte les images dessinées en route et à l'arrêt.
- **Alertes** : pendant un trajet, `GET /alertes` d'Escale est relu toutes les 2 min (30 s après un échec) pour les 50 prochains kilomètres, ou
  autour de la voiture sans destination. `Alertes.kt` ne retient que celles du trajet et du bon sens, puis les annonce une seule fois, à 1500, 800 ou 400 m selon la
  vitesse ; les travaux, les voies fermées et les bouchons de moins de 2 min s'affichent sans voix. Sans destination, il regarde 800 m droit devant. Le téléphone montre un bandeau, la voiture
  une alerte Android Auto de 5 s (rien avant l'API 5), puis une étiquette au-dessus du compteur, avec le signe posé sur la carte, jamais les deux ensemble, tant que l'alerte est à moins de 1500 m ou en cours (« encore 2,3 km »). Le retard des bouchons s'ajoute à l'heure d'arrivée ;
  dans un bouchon, il baisse avec la longueur qui reste. Dans la voiture, une alerte n'ouvre pas sa fenêtre tant qu'un détour est proposé : Android Auto n'en montre qu'une, et le bouton « Prendre » disparaîtrait.
- **Questions dans la voiture** : détour, reprise et « Aller ici ? » restent 10 s à l'écran, puis le choix attend dans « Où aller ».
- **Retard au-delà de 50 km** (`Circulation.kt`, sans Android) : les bouchons en route ne sont lus que sur 50 km, alors qu'Escale les compte sur 200 km. L'appli part donc du retard donné par le serveur, retire celui des
  bouchons déjà lus et garde le reste pour plus loin, jusqu'à ce que la lecture les atteigne. Un bouchon lointain qui se dissipe compte encore jusqu'à ce que la lecture dépasse ces 200 km, sauf si le serveur redonne le trajet entre-temps.
- **Limitation de vitesse** (`Limitation.kt`) : elle vient des données OpenStreetMap de Valhalla. Avec une destination, elle arrive avec le trajet ; sans destination ou hors du trajet, le
  téléphone la lit lui-même dans la carte routière qu'il a gardée, à partir des huit dernières positions, qui ne sortent pas du téléphone ; à l'arrêt, une seule suffit. Le panneau et le gendarme mordent sur le rond de la vitesse, avec 3 dp d'écart (`Cadran.kt`, commun au téléphone et à la voiture), qui passe
  au rouge au-delà de 5 km/h de trop ; au bout de 4 s, la voix le dit une fois. Pas de panneau quand la limite est inconnue. Deux cas l'abaissent, et une étiquette dit lequel :
  - **Temporaire** : limitation de chantier publiée par Bison Futé, sur son tronçon et dans son sens. Elle ne couvre que les routes nationales non concédées ;
  - **Pluie** : 110 au lieu de 130, 100 au lieu de 110, 80 au lieu de 90 sur une route à double sens. `GET /meteo` d'Escale est relu toutes les 5 min avec la position arrondie au dixième de degré
    (environ 10 km) ; sans réponse depuis 30 min, la pluie est oubliée. Le brouillard (50 km/h sous 50 m de visibilité) n'est pas connu.

  Le panneau de la route fait foi.
- **Éviter les bouchons** : au départ, le trajet sans bouchon est proposé s'il fait gagner au moins 2 min. En route, si le retard atteint 3 min ou qu'une route est
  fermée devant, l'appli cherche mieux toutes les 5 min, et aussitôt quand une nouvelle fermeture apparaît (après la première minute du trajet), puis propose l'autre trajet pendant 45 s, à l'écran et à la voix.
  La proposition attend un moment calme : aucune alerte à l'écran et aucune manœuvre avant 40 s. S'il ne vient pas en 2 min, 20 s sans manœuvre suffisent. Elle donne l'heure d'arrivée, l'avance et l'écart de péage ; l'autre trajet est tracé sur la carte, qui le montre en entier 10 s puis revient à la voiture, sauf si tu l'as déplacée. Le gain compare des durées calculées en même temps par le serveur, sur la même distance ; si le trajet suivi n'est
  pas dans sa réponse, il ne compte que les bouchons des 50 prochains kilomètres. Pour éviter une fermeture, le temps en plus est affiché et dit. Un trajet qui passe par une fermeture connue n'est jamais proposé ;
  une fermeture en un seul point compte à moins de 15 m du tracé. Rien ne change sans accord.
  Les bouchons viennent de Bison Futé, qui ne suit que des routes nationales et des autoroutes sans péage, surtout autour des villes. L'écran de choix dit donc « Bouchons connus sur 61 km » quand le trajet n'est pas suivi en entier.
  Si aucune partie n'est suivie ou si Bison Futé ne répond pas, il indique « Bouchons inconnus ». Quand Bison Futé ne répond pas, un autre trajet n'est proposé en route que pour éviter une fermeture.
- **Accueil du téléphone** : tout est dans le panneau du bas : la recherche, les deux derniers trajets, Maison, Travail, Favoris, Carburant, Parking et Recharge, puis « Rouler sans destination ».
- **Lieux gardés** (`Carnet.kt`) : plusieurs maisons, plusieurs lieux de travail, des favoris et les 8 derniers lieux choisis, sur le téléphone seulement (sauvegarde Android coupée). Toucher
  Maison ouvre directement le choix des trajets s'il n'y en a qu'une, sinon l'appli les liste d'abord. Le cœur d'une destination l'ajoute aux favoris. Dans la voiture, « Où aller » les liste sous un champ de recherche, puis
  demande de choisir le trajet ; en roulant, Android Auto bloque le clavier et ne laisse que la dictée.
  Un appui long sur un dernier trajet propose de le retirer ; « Tout effacer », dans la recherche, peut être annulé pendant 6 s.
- **Paramètres** (`EcranParametres.kt`, valeurs dans `Reglages.kt`) : ouverts par la roue dentée de l'accueil, ou par « Modifier » après un appui long sur Maison, Travail ou Favoris. Ils règlent, dans l'ordre de l'écran, les lieux gardés, les préférences de trajet, le carburant et la consommation (qui servent au coût du trajet ; 6,5 L/100 km sans réglage), la voix, le compteur,
  le panneau de limitation, leur affichage sans destination, la carte (jour ou nuit, taille des noms de rues, nom de la rue où tu roules, téléchargement en Wi-Fi seulement) et la flèche. Chaque section est un groupe de lignes sur un fond `surface` (styles `Groupe` et `Lignes`, `interrupteur.xml` pour une ligne à bascule), les statistiques aussi. Une pilule sert à choisir, une ligne avec icône à agir, une ligne avec chevron à ouvrir une page, une ligne rouge à effacer. Un lieu supprimé se remet avec « Annuler » pendant 8 s. La voiture les suit en une seconde. Les péages sont exclus ; les
  autoroutes et les ferries sont évités quand un autre chemin existe. Un trajet en cours garde les préférences de son départ.
- **Jour et nuit** (`Ecran.kt`) : réglage Automatique, Jour ou Nuit. Automatique suit le thème du téléphone et passe en sombre au coucher du soleil pendant un trajet, avec ou sans destination ; l'appli reste ensuite en sombre
  jusqu'au lever du soleil, même trajet fini. Le téléphone calcule l'heure du coucher à partir de sa position, sans réseau. Dans la voiture, Android Auto décide.
- **Télécharger en Wi-Fi seulement** : réglage éteint par défaut. Allumé, la carte du trajet et les tuiles routières gardées pour rouler sans réseau ne se téléchargent que sur un réseau qu'Android ne tient pas pour limité :
  le partage de connexion d'un autre téléphone compte en général comme limité. Un téléchargement commencé s'arrête en quittant le Wi-Fi et reprend au suivant. La carte affichée, les trajets et les alertes passent toujours par le réseau mobile.
- **Journal des trajets** (`Journal.kt`) : un fichier par conduite, avec ou sans destination, sur le téléphone seulement. Les 20 derniers sont gardés, 5 Mo au plus chacun. Les paramètres permettent de l'enregistrer dans un fichier ou de
  l'effacer. Par défaut, il ne contient ni position, ni adresse, ni nom de rue, ni texte dit par la voix : seulement l'heure du départ, puis une ligne JSON par évènement, avec `t` en millisecondes depuis ce départ.
  - `calcul` : durée d'un recalcul, sur le serveur et sur le téléphone (`par`), et son résultat. `trajet` dit lequel est suivi, `hors_route` pourquoi il a été demandé.
  - `voix` : chaque message ajouté, dit, fini, reporté (son refusé), périmé ou inutile. `consigne` donne la distance de la manœuvre au moment où elle est dite.
  - `appel` : service d'Escale ou de Keycloak, sans ses paramètres, code de réponse ou type d'erreur, durée. `routes_gardees` : téléchargement des tuiles routières.
  - `gps`, `sources_manquantes`, `detour_propose`, `detour_accepte`, `arrivee`, `fin`. Sans `fin`, l'appli a été coupée ; `sortie_precedente`, au départ suivant, donne l'heure et le
    [motif d'Android](https://developer.android.com/reference/android/app/ApplicationExitInfo#constants_1) (4 : plantage, 5 : plantage du moteur de carte ou de trajet, 3 : manque de mémoire).
  - `plantage` : types d'erreur et lignes de code, sans leur message, qui peut contenir une adresse.
  - `trace`, `position` : seulement avec le réglage « Garder les positions », éteint par défaut, et avec une destination. Le tracé et ses consignes, puis chaque position du GPS et ce que `Guide.kt` en a fait. L'éteindre arrête aussitôt l'écriture ; ce
    qui est déjà écrit reste jusqu'à « Effacer » ou jusqu'à 20 conduites plus tard. Un tel journal montre où la voiture est passée : ne pas le joindre à une issue ni à une PR.
  - **Rejouer** : l'ordre des messages vocaux d'un journal enregistré est refait par la vraie file vocale, et le guidage par `Guide.kt` si les positions y sont. Le test échoue s'ils diffèrent de ce qui s'est passé en voiture.

    ```sh
    VIRAGE_JOURNAL=/chemin/virage-journal.txt ./gradlew testDebugUnitTest --rerun --tests '*JournalTest*'
    ```
- **Musique en cours** (`Musique.kt`) : réglage éteint par défaut. Dans la voiture seulement, le titre et l'artiste de l'appli qui joue s'affichent sur deux lignes au-dessus du panneau d'arrivée, ou en bas à gauche sans destination, où le bandeau s'élargit jusqu'à 420 dp pour montrer le texte en entier ; rien en pause, et le titre seul pendant une alerte. Android Auto ne donne pas la hauteur de ce panneau : `Bandeau.kt` la suppose de 84 dp. Le téléphone les lit dans la
  session multimédia d'Android et ne les envoie ni ne les garde. Android réserve cette lecture aux applis qui ont l'accès aux notifications : le réglage ouvre la page où l'accorder. Virage déclare n'en vouloir aucune, et son écouteur est vide.
  Si la page dit « paramètre restreint » (appli installée hors du Play Store), ouvrir Paramètres › Applications › Virage, menu ⋮, « Autoriser les paramètres restreints ».
  La [règle NF-2 de Google](https://developer.android.com/docs/quality-guidelines/car-app-quality) réserve la carte à la conduite : ce réglage peut faire refuser une publication publique.
- **Flèche** (`Fleche.kt`, `Modele.kt`) : une voiture en 3D, cinq autres formes en relief, six couleurs, trois tailles et trois contours. Le téléphone calcule lui-même le dessin, ombre comprise, selon
  l'inclinaison de la carte et le cap, et le refait quand l'un des deux change de 3° ; il garde au moins 40° d'inclinaison pour que le relief se voie aussi sur une carte à plat. La voiture (`assets/voiture.glb`) est produite
  par `node scripts/virage/voiture.mjs`.
  - **Modèle 3D importé** : un fichier `.glb` de 20 Mo et 150 000 triangles au plus, gardé sur le téléphone. Ses couleurs et ses textures de base sont reprises ; un bouton le tourne d'un quart de tour s'il est de travers. Les
    fichiers compressés (Draco, Meshopt), `.gltf`, `.obj` et `.stl` sont refusés, et les animations ignorées.
  - **Image importée** : choisie avec le sélecteur de photos d'Android, sans autorisation, elle reste à plat sur la carte. Elle est réduite à 256 px, arrondie si elle n'a pas de transparence. Son haut pointe vers l'avant.
- **Carburant sur le trajet** : le bouton pompe liste jusqu'à six stations de la moins chère à la plus chère, à moins de 8 min de détour, mesuré en évitant ce que le trajet évite (péages, autoroutes, bateaux). Chaque station donne sa marque et l'âge de son prix. Sur le téléphone tenu droit, la carte montre le prix de chacune au-dessus de la liste, et un appui sur un prix vaut un appui sur la ligne. En choisir une l'ajoute comme étape,
  puis le guidage reprend vers la destination. L'étape se retire par un bouton sur le téléphone, et en haut de cette liste dans la voiture.
- **Zones de danger** : l'appli ne connaît que des tronçons, jamais une position précise ([Escale](../escale/README.md#alertes-routières)). Quand le serveur connaît leur sens, celles de l'autre sens sont ignorées : ni voix, ni rond, ni trait sur la carte. Sans destination, leur trait ne disparaît qu'à 800 m, quand l'appli voit que la voiture prend cette route. Elles sont en bleu, avec un gendarme, et un rond gendarme s'affiche au-dessus du compteur, à côté de la limitation, de 1500 m avant la zone jusqu'à sa fin, sans étiquette ni alerte Android Auto ;
  les autres alertes sont ambre, avec un signe par type (`Nature`, dans `Signes.kt`) : accident, bouchon, travaux, obstacle ou véhicule arrêté, route ou voie fermée, météo, limitation. Aucun contrôle routier n'est signalé.
- **Sans réseau** : au départ, `HorsLigne.kt` enregistre le Plan IGN au zoom 14 sur 600 m de chaque côté du trajet, dans le cache de MapLibre (un seul trajet à la fois, environ 30 Mo pour 400 km). Les
  zones de danger et les incidents de tout le trajet sont lus d'avance et gardés en mémoire, sans être écrits sur le téléphone. Les bouchons ne sont lus que pour les 50 prochains kilomètres,
  car ils changent vite. La carte et les dernières alertes restent donc. Quand plus aucune alerte n'arrive depuis 6 min, l'étiquette au-dessus du compteur dit « Alertes d'il y a N min »,
  ou « Sans alertes » si aucune n'a été reçue ; au bout d'une minute, la voix le dit une fois, puis annonce le retour. « Alertes incomplètes » signale qu'une source manque.
- **Étiquette au-dessus du compteur** : une seule à la fois, dans cet ordre : « GPS perdu » (sur le téléphone, quand la bande sous la consigne ne le dit pas), alertes en panne, raison d'une limitation abaissée, « Bouchons inconnus » ou « Alertes incomplètes ».
  En conduite, les avis sur les alertes et les bouchons se cachent : ils ne s'affichent qu'avant de rouler ou après 2 min d'arrêt, donc pas à un feu rouge. La voix, elle, dit toujours la panne et le retour des alertes.
- **Sources** : la mention des sources s'affiche 10 s à l'ouverture de la carte, puis disparaît, comme l'admettent les [règles d'OpenStreetMap](https://osmfoundation.org/wiki/Licence/Attribution_Guidelines). La
  liste complète reste sur le téléphone, dans la recherche, sous « Sources et licences ».
- **Recalcul sans réseau** (`Secours.kt`) : au départ, le téléphone garde les tuiles routières de Valhalla à 3 km autour du trajet, ou autour de la voiture sans destination. Si le serveur ne répond pas, le
  trajet est calculé sur le téléphone par [valhalla-mobile](https://github.com/Rallista/valhalla-mobile), avec les mêmes consignes et les mêmes limitations, mais sans péage, carburant ni bouchons ; il
  s'appelle « Sans réseau ». Les tuiles viennent de `GET /carte-routiere` d'Escale, 1 Go au plus, les plus anciennes effacées d'abord. Quand le serveur reconstruit sa carte, l'ancienne
  reste utilisée jusqu'à ce que toutes les tuiles voulues de la nouvelle soient sur le téléphone, puis elle est effacée.
  Une tuile urbaine dense (Utrecht, 25 km de côté) pèse 6 Mo sur le téléphone et 2 Mo à télécharger ; le total pour un long trajet en France reste à mesurer.
- **Lieux proches** : stations (par prix, pour le carburant choisi), parkings et bornes à moins de 15 km. Les stations sont aussi sur la carte, comme pour le carburant sur le trajet. En toucher un calcule le trajet.
- **Voix** : « Tout », « Alertes seulement » (zones de danger, incidents, détours et vitesse, sans les virages) ou « Rien » ; le bouton de la carte coupe et remet le dernier choix. Elle tutoie : `tutoyer` (`Trajets.kt`) réécrit les phrases de Valhalla, qui vouvoie. Une consigne immédiate coupe la parole au reste ; une alerte coupée est redite ensuite. Une annonce qui a dû attendre est dite avec la distance du moment, et jetée seulement si la suivante ou la manœuvre l'a rendue inutile ; une alerte est jetée au bout de 10 s (`FileVocale.kt`). Quand Android refuse ou reprend le son (appel téléphonique), la voix se tait ; elle redit au retour du son la consigne encore valable. Deux alertes de même nom à plus de 300 m l'une de l'autre sont dites toutes les deux. Synthèse vocale du téléphone, en français. GrapheneOS n'en fournit pas : installer un moteur de synthèse, sinon l'appli prévient et
  guide sans parler.
- **Lecteur d'écran** (TalkBack, sur le téléphone) : il annonce une fois chaque nouvelle manœuvre, l'arrivée, chaque nouvelle alerte, l'entrée dans une zone de danger et un détour proposé, jamais la distance qui baisse.
- **Connexion** : compte plbls.fr dans le navigateur (code et PKCE, client Keycloak `plbls-virage`), jamais dans la voiture. Elle est obligatoire : sans elle, le téléphone
  n'affiche que sa présentation et « Se connecter », et la voiture renvoie au téléphone. La position est demandée ensuite, avec sa raison ; les notifications, au premier trajet. Une session gardée ouvre l'appli même sans réseau, et une session refusée en route ne coupe rien tant que le service de trajet tourne. Le jeton de
  renouvellement est chiffré par une clé du Keystore Android. Le compte doit avoir la permission
  `virage:access`, propre à Virage : `escale:access` ne suffit pas et n'est pas nécessaire.
  - **Renouvellement** (`Jetons.kt`) : un seul à la fois, 30 s au plus. Un appel n'attend que son propre délai ; le renouvellement continue sans lui et sert au suivant. Une réponse perdue est redemandée avec le même jeton,
    ce que Keycloak n'accepte qu'avec [*Refresh Token Max Reuse* à 1](../security/keycloak.md#réponse-perdue). Seul un refus de Keycloak ferme la session : une panne du serveur ou du Keystore la garde.
  - **Se déconnecter** : en bas des paramètres. Le trajet s'arrête, le jeton est effacé du téléphone et la session est fermée chez Keycloak s'il y a du réseau ; sinon elle y reste jusqu'à son expiration.
- **Service de trajet** : un service de premier plan garde la position écran éteint. Il démarre avec Android Auto ou par le bouton du téléphone, et s'arrête à la
  déconnexion, par le bouton ou par la notification. Tant que la voiture est branchée, il repart après la fin d'un trajet, pour garder la limitation et les alertes : la notification le dit et n'a alors pas de bouton d'arrêt.
  Il ne repart pas quand Android Auto l'arrête parce qu'une autre appli guide : il attend que Virage revienne à l'écran ou qu'une destination soit choisie. Pendant un trajet, la notification montre la prochaine manœuvre, son dessin, l'heure d'arrivée, la durée et la distance ; elle porte aussi la consigne pour l'écran de la
  voiture. Si Android ferme l'appli faute de mémoire, le service redémarre et reprend le trajet ; s'il n'y arrive pas, une notification « Guidage interrompu » le dit. Si Android refuse le service, ou si la voix française manque, la voiture le dit.

## Statistiques

Paramètres › Statistiques (`EcranStatistiques.kt`) montre les trajets comptés par [Sablier](../sablier/README.md) : total, mois et semaine en cours, ou entre deux dates, en trois groupes (distance, temps, coût estimé).
L'écran lit `GET /virage` de Sablier (`SABLIER_PUBLIC_URL`), qui demande `sablier:access` en plus de `virage:access`.

- **Accord** : éteint par défaut, donné sur cet écran, retiré à la déconnexion. Sans lui, rien n'est mesuré ni envoyé. Le retirer jette ce qui attend sur le téléphone et propose d'effacer ce qui a été envoyé.
- **Trajet compté** : du départ à l'arrêt du service de trajet, avec ou sans destination, donc aussi en veille dans Android Auto. Moins de 200 m ne compte pas.
- **Mesures** (`Roulage.kt`) : la distance vient de la vitesse, aucune position n'est lue. La vitesse maximale demande deux positions précises de suite et ne se compare jamais à la limitation. Un arrêt de 30 min ou plus
  est un stationnement, pas du temps à l'arrêt ; 10 min d'arrêt font une pause. La nuit va de 22 h à 6 h. Le temps dans les bouchons, le carburant et les péages ne sont connus qu'avec une destination, au prorata du trajet suivi.
- **Envoi** (`Statistiques.kt`) : un résumé par trajet, sans aucun lieu, à [Escale](../escale/README.md#statistiques-de-conduite). Sans réseau il attend, et repart à la fin du trajet suivant ou à l'ouverture de l'écran.
  Le trajet en cours est sauvé chaque minute : si Android ferme l'appli, il est compté au redémarrage.

## Compiler

JDK 17 au moins, SDK Android avec `platforms;android-37.0`, `build-tools;36.0.0` et `ndk;28.2.13676358` (il réduit le moteur Valhalla de 133 à 8 Mo), variable `ANDROID_HOME`.

```sh
cd apps/virage/android
./gradlew lint testDebugUnitTest assembleDebug
./gradlew connectedDebugAndroidTest
```

La seconde commande demande un émulateur ou un téléphone, et le réseau. Elle rend l'écran de la voiture sur une surface simulée de 800 × 480 et
vérifie que la carte y est dessinée. Sur un émulateur, placer d'abord son GPS à Brest (`adb emu geo fix -4.479738 48.407814`), sinon il déplace la carte pendant l'essai du cadrage.
Le workflow `_virage.yml` la lance dans un émulateur Android 17 sur la PR de version, quand Virage a changé. Un échec, ou un test unitaire rouge, retient l'AAB et l'APK : si l'émulateur seul est en cause, relancer les jobs en échec. Elle n'est pas lancée sur les PR, qui ne font que compiler ces tests. L'image obtenue est dans `Android/data/fr.plbls.virage/files/voiture.png`.

Les adresses de Keycloak, d'Escale et de Sablier viennent de [`plbls.env`](../../plbls.env) au moment de la compilation ; les variables `KEYCLOAK_ISSUER`, `SABLIER_PUBLIC_URL` et
`ESCALE_PUBLIC_URL` les remplacent. La version de debug accepte le HTTP simple, pour un serveur local.

## Droits et serveur

Les routes de Virage sont servies par `escale-api`, qui a déjà Valhalla et les imports : déployer Virage revient à déployer Escale. Les droits sont ceux d'une
application à part, `virage`, chez aegis. À faire une fois, avant le déploiement :

1. Créer `secret/virage` dans Vault avec `AEGIS_TOKEN_VIRAGE` (`openssl rand -hex 32`).
2. Ajouter aux variables de la stack le contenu de [`deploy/virage/.env.example`](../../deploy/virage/.env.example).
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

Deux numéros, tous deux automatiques :

- la version affichée (`versionName`) est `virage` dans [`.version`](../../.version). La PR de version la monte d'après les fusions en attente : `feat/` donne une mineure, le reste un correctif
  ([règles](../estompe/AGENTS.md#version-montée-à-la-livraison)) ;
- le numéro interne (`versionCode`), que Google Play exige toujours plus grand, est celui de l'exécution du workflow `livraison`.

Pour livrer : fusionner la PR `chore(version)` : la CI crée le tag `virage-vX.Y.Z` à cette version (en secours, `scripts/creer-tags.bat`). Le workflow `livraison` lancé par ce tag reprend alors
`app-release.aab` (Google Play) et `app-release.apk` (téléphone seul) de la PR de version, à récupérer dans son artefact `virage-X.Y.Z`. Un tag différent de `.version` est refusé.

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

- Le Plan IGN couvre la France : hors des frontières, la carte est peu ou pas détaillée.
- Sans réseau, la carte est moins détaillée et le trajet recalculé ignore bouchons, fermetures et péages. Loin du trajet prévu, là où rien n'a été gardé, le recalcul échoue.
- L'écart de péage d'un détour n'est donné que si le trajet suivi est dans la réponse du serveur ; sinon, la proposition donne le péage de l'autre trajet.
- Une station absente du référentiel des marques garde son adresse pour nom.
- Dans une voiture dont Android Auto est antérieur à l'API 5, le détour est signalé par un message et s'accepte dans « Où aller » ou sur le téléphone, et les alertes n'ont que la voix et l'étiquette.
- Le Desktop Head Unit ne prouve pas que l'appli apparaît dans une voiture : il accepte aussi les sources inconnues.
