# Escale

Service de voyages de plbls.fr, ouvert dans Estompe (section Voyages) : préparer un voyage en voiture en France sur une carte, sur un ou
plusieurs jours (départ, arrêts, points de passage, nuits, destination), en estimer le coût (péage, carburant, hôtel) et le partager dans
un message d'Estompe. Le voyage est personnel : pas de co-édition, pas de lien public, pas d'évènement WebSocket ; les destinataires d'un
partage le relisent à l'ouverture.

| Où | Quoi |
|---|---|
| [`api/escale`](../../api/escale/README.md) | API Rust (axum, sqlx), membre du workspace Cargo, base `escale` de PostgreSQL : voyages, calcul, imports |
| [`openapi.yaml`](openapi.yaml) | routes, vérifiées par un test : chaque route du code y figure, et rien d'autre |
| [`deploy/escale/.env.example`](../../deploy/escale/.env.example) | secrets du service `escale-api` de [`deploy/escale/docker-compose.escale-api.yml`](../../deploy/escale/docker-compose.escale-api.yml) |
| `web/estompe/src/sections/escale` | section Voyages de l'app Estompe, décrite dans [`web/estompe/README.md`](../../web/estompe/README.md) |

Le service `valhalla` du compose ([`deploy/README.md`](../../deploy/README.md)) calcule les itinéraires ; seul `escale-api` le joint.

## Permission

Le service sert deux applications, déclarées séparément à aegis par un manifeste renvoyé toutes les 10 minutes. Leurs permissions sont fermées par défaut et
indépendantes : l'une n'ouvre pas l'autre.

| Permission | Jeton | Ouvre |
|---|---|---|
| `escale:access` | `AEGIS_TOKEN_ESCALE` | tout Escale : ses voyages, ses véhicules, le calcul, la recherche d'hébergements et la lecture des voyages partagés |
| `virage:access` | `AEGIS_TOKEN_VIRAGE` | les routes de l'appli [Virage](../virage/README.md) : `/trajets`, `/trajets/carburant`, `/alertes`, `/lieux`, `/recherche`, `/virage/invitation`, `/virage/statistiques` |

Chaque route relève d'une de ces permissions ou d'une exception motivée : la santé et `GET /me`. La table des routes l'impose
(`api/escale/src/routes.rs`). Estompe n'affiche l'entrée Voyages que si `GET /me` d'Escale annonce `escale:access`.

- Si aegis est injoignable, les routes soumises à la permission répondent 503 `aegis_unavailable`.
- Sans son jeton, les routes d'une application sont refusées.

Authentification : cookie de session du gateway ou `Authorization: Bearer` (apps natives), vérifié par `GET /auth/me` du gateway. Une
requête modifiante avec cookie doit porter une `Origin` de `ESCALE_ALLOWED_ORIGINS`.

## Carte

MapLibre GL JS affiche le Plan IGN vectoriel : les tuiles, sprites et glyphes viennent directement de la Géoplateforme
(`https://data.geopf.fr/`, gratuite, sans clé), le style est une copie du style IGN `PLAN.IGN/standard.json` hébergée par l'app
(`web/estompe/public/voyages/plan-ign.json`) et décliné en variante sombre selon le thème d'Estompe. Ni tuile OpenStreetMap ni Google.
La recherche d'adresse passe par le géocodage de la Géoplateforme. Attribution affichée : « © IGN – Plan IGN · itinéraire Valhalla,
données © contributeurs OpenStreetMap ». La carte ne fonctionne qu'en ligne.

## Étapes

Un voyage complet est une liste ordonnée de 2 à 60 étapes ; la première est le seul **Départ** (lieu, date et heure), la dernière la seule
**Destination**. Entre les deux :

- **Arrêt** : lieu et durée (1 à 1440 min) ; il découpe l'itinéraire (`break` pour Valhalla) ;
- **Point de passage** : lieu sans arrêt (`through`) ;
- **Nuit** : termine un jour. 30 nuits au plus, jamais deux de suite. Une nuit est **fixée** si elle a un lieu (hôtel choisi ou lieu
  saisi) ; sinon elle suit ses **règles** (au moins une).

Coordonnées limitées à la France métropolitaine et à la Corse (lat 41,0 à 51,5, lon −5,8 à 9,9). Un voyage en brouillon
s'enregistre étape par étape (création, `PUT` et `PATCH` des étapes) : liste vide, départ seul, ou sans destination encore. Seules les
règles de structure s'appliquent alors (60 étapes et 30 nuits au plus, un départ seulement en premier, une destination seulement en
dernier, jamais deux nuits de suite, un lieu pour toute étape autre qu'une nuit, une règle pour une nuit sans lieu). Le calcul exige le
voyage complet (422 `invalid_steps` sinon).

`PUT /voyages/{id}/etapes` remplace toute la liste (corps `{"etapes": [...]}`, jamais un tableau nu). Une entrée qui porte l'`id` d'une
étape existante la reprend : les champs omis (lieu, règles, hôtel, options, péage manuel) et l'hébergement choisi sont gardés.
`PATCH /voyages/{id}/etapes/{eid}` modifie une seule étape (nom, lieu, règles de nuit, hôtel, options, péage manuel, hébergement) ;
déplacer le lieu d'une nuit oublie son hébergement.

## Nuits à règles

Règles combinables, la **première limite atteinte** l'emporte et le calcul l'indique (`nuit.raison`) :

| Règle | Champ | `raison` |
|---|---|---|
| heure limite (locale, Europe/Paris, le jour du départ) | `nuit.heure_limite` (`"19:00"`) | `heure_limite` |
| durée de conduite maximale du jour (30 à 900 min) | `nuit.conduite_max_min` | `duree_conduite` |
| distance maximale du jour (10 à 2000 km) | `nuit.distance_max_km` | `distance` |
| point placé à la main, projeté sur l'itinéraire | `nuit.point` | `point_manuel` |

Sans limite atteinte, la nuit tombe au bout du tracé (`aucune_limite`) ; une nuit fixée a `raison: "fixee"`. Une heure limite qui tombe
pendant un arrêt ou une pause garde la position de cet arrêt ou de cette pause. La nuit n'est jamais placée avant le dernier arrêt ou
point de passage intermédiaire du jour. Pour une nuit à règles, l'itinéraire du jour est d'abord calculé jusqu'à l'étape suivante qui a
un lieu, puis coupé au point retenu.

Dans l'éditeur, « Ajouter une nuit » ouvre directement une nuit sans lieu : son champ « Arriver à l'hôtel vers » règle l'heure limite
(19:00 par défaut), avant la destination. Les autres règles, le rayon et la reprise se règlent ensuite sous la nuit. Une nuit placée sur
un lieu repasse aux règles avec « Placer plutôt d'après l'heure d'arrivée ».

Le point calculé est affiché avec un rayon (`nuit.rayon_km`, 1 à 50, 15 par défaut). `GET /voyages/hebergements?lat=&lon=&rayon_km=`
liste les hébergements DATAtourisme dans ce rayon (100 au plus, triés par distance, sans prix ; `rayon_km` hors de 1 à 50 ou position
hors de France : 400 `invalid_position`). En choisir un (`PATCH` de l'étape avec `hebergement_id`) copie son nom, son site et sa position
dans l'étape (une réimportation ne casse pas le voyage) et fixe la nuit ; le jour suivant repart de l'hôtel.

Le jour suivant part du point de la nuit à l'heure de reprise (`nuit.reprise`, 08:00 par défaut), à la date locale d'arrivée avancée
du nombre de nuits d'hôtel (`hotel.nuits`), ou d'une nuit de moins si l'arrivée a lieu avant 04:00 locale ; jamais avant l'arrivée.

## Pauses

Réglables par voyage (`PATCH /voyages/{id}`, `pauses`) : 20 min toutes les 2 h par défaut (`toutes_min` 30 à 480, `duree_min` 5 à 120),
désactivables. Une pause est placée dès que la conduite continue atteint l'intervalle, sauf s'il reste moins de 10 min de conduite dans
le jour ; un arrêt au moins aussi long qu'une pause remet le compteur à zéro. Les pauses comptent dans les heures de passage
(`duree_totale_s`), pas dans la durée de conduite.

## Itinéraire (Valhalla)

Le calcul (`POST /voyages/{id}/calcul`, 10 par minute et par compte) découpe le voyage en jours et demande à Valhalla (`/route`, profil
`auto`) la géométrie, la durée, la distance et les manœuvres de chaque jour. Options par jour, portées par l'étape qui commence le
jour (départ ou nuit) : éviter les péages (`exclude_tolls`, fiable), les autoroutes et les ferries (`use_highways`, `use_ferry` à 0 :
préférence, pas garantie). Le résultat est enregistré dans le voyage (`calcul`) ; toute modification du voyage, de ses étapes ou de son
véhicule le marque à recalculer (`calcul_perime`).
Un calcul enchaîne plusieurs appels à Valhalla par jour (itinéraire, péages, variante sans péage, 20 s au plus chacun) : l'app l'attend
3 minutes, au lieu des 30 s des autres appels. Elle distingue un calcul trop long (délai dépassé ou 504), une absence de réseau
(`navigator.onLine` faux) et un serveur injoignable ; aucun calcul n'est relancé tout seul à la reconnexion.

Erreurs : 501 `no_routing` si `ESCALE_VALHALLA_URL` est vide, 502 `routing_unavailable` si Valhalla ne répond pas (dont pendant son
premier build), 422 `no_route` s'il ne trouve pas d'itinéraire, 422 `invalid_steps` pour un voyage incomplet.

### Trajets immédiats

`POST /trajets` calcule le trajet entre deux points pour l'appli GPS Virage : le plus rapide et, s'il a un péage, le même sans péage, chacun
avec son tracé complet, sa durée, son péage, son carburant (mêmes règles que ci-dessous) et ses manœuvres : numéro de type de Valhalla,
indice du point de départ dans le tracé, durée, rue, numéro de sortie (`numero`), panneau, voies et consignes écrites et parlées en français.
`voies` donne les voies de gauche à droite, chacune en `[directions, à prendre]` : deux masques de bits de Valhalla (`turn_lanes`), le second à 0 pour une voie à ne pas prendre. `depart.cap` (degrés, facultatif) évite
de proposer un demi-tour quand la voiture roule déjà. `etape` ajoute un arrêt, `eviter_peages` écarte les péages ; `eviter_autoroutes` et `eviter_ferries` les évitent quand un autre chemin existe. `recalcul`, envoyé par une voiture sortie de son
trajet, ne rend que le meilleur trajet, sans variante sans péage ni tarif de péage, pour répondre plus vite. Rien n'est enregistré ni écrit dans les logs.

- **Limitations** : `limites` donne la vitesse autorisée le long du tracé (`edge.speed_limit` de `/trace_attributes`, soit le `maxspeed` d'OpenStreetMap), par morceaux de
  100 km au plus, et dit si la route est à double sens sans séparation. `null` quand OpenStreetMap ne la connaît pas : elle n'est jamais devinée.
- **Trafic** : `duree_s` est celle de Valhalla ; `retard_s` additionne les bouchons connus des 200 premiers kilomètres qui suivent le tracé dans le bon sens. Au-delà de 3 min, ou si une route est
  fermée, un second calcul exclut ces tronçons (`exclude_locations`, 50 points au plus) et donne `sans_bouchon` s'il fait gagner au moins 2 min.
  Un calcul attend les états du trafic 3 s au plus en tout ; le téléchargement continue et sert au calcul suivant. `trafic` donne, pour chaque trajet, l'état des bouchons
  (`fraiche`, `ancienne`, `absente`) et `active: false` sans source configurée. `verifie_m` est la longueur du trajet réellement suivie par des capteurs, en un ou plusieurs morceaux
  (cherchée sur 200 km, 0 si l'état est `absente`) : ailleurs, `retard_s` à 0 ne veut pas dire « pas de bouchon ».
- **Fermetures** : celles de Bison Futé comptent sur tout le trajet, même sans état du trafic. Une fermeture connue par un seul point ne compte que si
  le tracé y passe à moins de 15 m, pour ne pas prendre l'autre chaussée d'une route à deux fois deux voies.
- **Radars** : `radars` compte les [zones de danger](#alertes-routières) que le tracé traverse dans leur sens, avec les règles des alertes de Virage. C'est un nombre de zones, sans leur place : deux appareils
  voisins n'en font qu'une, et une zone sans sens connu compte dans les deux. `null` tant que le fichier des radars n'a pas été importé, et sur un `recalcul`.
- **Sans péage** : si ce second calcul échoue, seul `sans_peage` manque.
- **Carburant** : `carburant` et `conso_l_100` passent avant ceux du véhicule ; sans eux, E10 et 6,5 L/100 km. `par_defaut` dit que la consommation n'est pas connue.

`POST /trajets/carburant` prend un tracé et un carburant, et donne des stations peu chères à moins de 3 km, de la moins chère à la plus chère. Le tracé est coupé en six tranches
égales (50 km au moins) : la moins chère de chaque tranche est essayée d'abord, puis les suivantes, 20 essais au plus. Le détour est mesuré par Valhalla entre 10 km avant et
10 km après, avec `eviter_peages`, `eviter_autoroutes` et `eviter_ferries` s'ils sont donnés ; six stations sont gardées, à moins de 8 min.
Chaque station porte sa marque (`nom`, vide si inconnue) et la date de son prix (`prix_maj_at`).

### Statistiques de conduite

`POST /virage/statistiques` reçoit le résumé d'une conduite finie, avec ou sans destination, et le met dans la file de
[Sablier](../sablier/README.md) (`SABLIER_REDIS_URL`, `SABLIER_REDIS_PASSWORD`). Virage ne l'appelle qu'avec l'accord de la personne. Escale n'en
garde rien, et ne transmet que les mesures connues : un lieu ajouté par erreur à la requête serait ignoré. `DELETE /virage/statistiques` efface
de Sablier toutes les conduites de la personne.

L'identifiant créé par le téléphone rend l'envoi rejouable : une conduite reçue deux fois ne compte qu'une fois. File absente ou injoignable :
503 `statistics_unavailable`, le téléphone garde la conduite et la renvoie plus tard. Conduite invalide (400 `invalid_trip`) : ne pas la renvoyer.
Sablier écarte un évènement qu'il ne connaît pas : le déployer avant Escale.

### Alertes routières

`GET /alertes?bbox=ouest,sud,est,nord` (1,5° de côté au plus) renvoie en GeoJSON les alertes que Virage affiche et annonce, et l'état de
chaque source (`fraiche`, `ancienne`, `absente`) : une source en panne ne bloque pas les autres.

- **Zones de danger** : le fichier public des radars fixes ne sert qu'à l'import. Le ministère publie chaque liste annuelle dans un nouveau fichier :
  l'import lit le jeu de données et prend le dernier CSV ajouté. Une liste absente, illisible, sans ses colonnes ou qui compte moins des trois quarts des zones en place est refusée
  (`erreur` dans `voyage_imports`, avertissement dans les logs) : les zones en place restent, et un nouvel essai part 15 min plus tard. Chaque appareil est rattaché à une route par Valhalla
  (`/locate`, puis un `/route` qui y passe), et seul un tronçon de 4 km (autoroute), 2 km (hors agglomération) ou 300 m (agglomération : 50 km/h ou moins)
  est enregistré. L'appareil est entre 15 et 40 % ou entre 60 et 85 % du tronçon, à une place tirée d'un secret créé par la migration :
  stable d'un import à l'autre, jamais au centre. Si la route de l'appareil tourne, s'arrête ou est rejointe avant le bout du tronçon, il glisse le long de cette route pour ne pas
  commencer ni finir sur une autre ; il ne déborde que si la route est plus courte que lui. Position, numéro et type ne sont ni enregistrés (le sens lu l'est sous une empreinte salée du numéro et de la place), ni renvoyés, ni écrits dans les logs ; un
  appareil déjà couvert par une zone n'en crée pas de seconde. La route est cherchée à 60 m, puis à 150 m : le fichier arrondit certaines positions à une centaine de mètres.
  Le fichier officiel ne donne pas le sens contrôlé. Il vient de la fiche de l'appareil sur la carte officielle de la Sécurité routière (« TOURS vers BLOIS »), traduite en cap avec les communes de la Géoplateforme.
  Une fiche est lue une seule fois, à une par seconde (environ une demi-heure au premier import, dans une boucle à part des autres sources) ; une fiche absente ou dont la place diffère de la liste est relue à l'import suivant.
  Un appareil neuf ou déplacé est donc lu tout seul. Cinq échecs de suite arrêtent la lecture jusqu'à l'import suivant, sans bloquer les zones.
  Les tourelles (`ETT`, `ETU`) sont exclues : elles peuvent contrôler les deux sens et la carte n'en écrit qu'un.
  Sans fiche exploitable, le sens vient de `api/escale/src/import/sens_radars.csv` (numéro, cap et place), tiré des directions que le ministère publiait en 2018
  (« Rennes vers Lorient ») par `node scripts/virage/sens-radars.mjs <radars officiels> <radars 2018>`, pour les seuls appareils restés en place (même date de mise en service) ou remplacés exactement au même endroit, hors tourelles.
  Un numéro qui change de place d'une liste à l'autre (plus de 5 m) perd ce sens, comme un radar nouveau : la liste de 2025 a par exemple échangé les places de deux radars de Bourges.
  Le sens n'est retenu que si la place de l'appareil le confirme : au bord de la chaussée de ce sens, ou à droite d'une route à double sens. Une position donnée à moins de quatre décimales ne confirme rien. La zone porte alors `cap` et Virage l'ignore dans l'autre sens.
  Sinon (toutes les tourelles, les radars à double sens et les cas douteux), la zone vaut pour les deux sens : une alerte en trop plutôt qu'une alerte manquée.
- **Incidents** : Bison Futé (routes nationales non concédées). Seuls les évènements en cours d'une liste fermée de types sont gardés ; les
  commentaires libres et tout ce qui touche à un contrôle routier ne sont pas lus. Un accident, un bouchon ou un véhicule arrêté sans mise à jour depuis
  24 h est ignoré. Les limitations temporaires (`limitation`, avec `kmh`) et les fermetures sont tracées du début à la fin par Valhalla ; si le tracé fait un détour, seul le début est gardé.
  Les mentions « Uniquement de jour », « Uniquement de nuit » et « week-end et jours fériés » (exception) sont appliquées : l'import n'enregistre que le créneau en cours ou le prochain,
  dans `debut_at` et `fin_at`. Le flux ne donne pas les heures : ce sont celles du début et de la fin de l'évènement quand elles conviennent (20 h 30 à 6 h pour une nuit), sinon 21 h à 6 h ou 7 h à 20 h.
  Une fermeture ou une limitation dont la période n'est pas comprise est ignorée. Une bretelle fermée est une `voie_fermee`, jamais une `fermeture`, et une limitation sur bretelle est ignorée.
- **Trafic** (`trafic.rs`) : états des routes publiés par Bison Futé (Traficolor), sans clé ni compte, lus à la demande et gardés 2 min en mémoire (15 min s'il ne répond plus, source `ancienne`). Après un échec,
  rien n'est redemandé pendant une minute. Un réseau en panne n'empêche pas de lire les autres, et une mesure de plus de 15 min est ignorée. Aucune position n'est envoyée.
  Un identifiant comme `35N0136T003_09D` donne le département, la route, la borne et le côté : le tronçon va de cette borne à celle de la station suivante du même côté (3 bornes au plus). Les autres stations sont placées par `refDir.csv`, et ignorées si `qtvDir.xml` ne leur compte aucun véhicule : un capteur mort y reste « congestionné » pendant des heures.
  Les états ne donnent pas de vitesse : le retard suppose 60 km/h en circulation dense et 25 km/h dans un bouchon, contre 90 km/h (valeurs tirées des capteurs de vitesse voisins ; peu de mesures dans un bouchon).
  Un bouchon déjà signalé par les incidents à moins de 500 m n'est pas doublé. `trafic=non` évite cette lecture.

### Météo et carte routière

- `GET /meteo?lat=&lon=` dit s'il pleut (ou neige) en ce moment, pour les limitations par temps de pluie. Open-Meteo est interrogé pour un point arrondi au dixième de degré, et la réponse
  gardée 10 min en mémoire. `pluie: null` si la source ne répond pas.
- `GET /carte-routiere` et `GET /carte-routiere/{version}/{niveau}/{tuile}` donnent les tuiles de Valhalla, lues dans son archive `valhalla_tiles.tar` par un montage en lecture seule du volume
  `valhalla-data`. Virage s'en sert pour recalculer un trajet sans réseau. La version est la date de l'archive : une tuile d'une autre version est refusée, car deux constructions ne se mélangent pas.

### Recherche de magasins

`GET /recherche?q=&lat=&lon=&rayon_km=` interroge [Photon](https://github.com/komoot/photon) (données OpenStreetMap), hébergé dans la stack et joint par Escale seul. Le texte cherché et la position ne sont
ni enregistrés, ni écrits dans les logs, ni envoyés hors du serveur.

### Lieux proches

`GET /lieux?genre=carburant|recharge|parking&lat=&lon=&rayon_km=` : stations (marque, prix de moins de 7 jours et date de chacun), bornes de recharge en accès libre
regroupées par emplacement, et parkings ouverts à tous, du plus proche au plus loin.

## Péage

Tronçons à péage repérés par `/trace_attributes` de Valhalla (arêtes `toll`, nœuds `toll_booth` ou `toll_gantry`) ; si la réponse
manque ou est illisible, repli sur les manœuvres marquées `toll`, sans gares, donc estimé.

- **Exact** : les deux nœuds extrêmes d'un tronçon sont à moins de 3 km d'une gare connue et le tarif gare à gare (dans un sens ou dans
  l'autre) est dans la grille importée (APRR d'abord). La correspondance des noms OSM et des noms de la grille passe par une
  normalisation (minuscules, accents, mots « péage », « gare », « sortie »… retirés), donc imparfaite.
- **Estimé** : sinon, `km × ESCALE_PEAGE_CENTS_KM` (9 c/km par défaut) × coefficient de classe (1 ; 1,5 ; 2,3 ; 3,1 ; 0,6 pour les classes
  1 à 5 ; seuls la classe 1 et le tarif au km viennent du besoin, les autres coefficients sont des hypothèses).
- Statut du jour : `exact` (tous les tronçons trouvés), `estime` (au moins un estimé), `aucun` (pas de péage ou péages évités),
  `manuel` (`peage_manuel_cents` saisi sur le départ ou la nuit qui commence le jour ; `calcule_cents` garde le montant calculé).

Comparaison : un jour avec péage est recalculé sans péage entre les mêmes extrémités ; `sans_peage` donne distance, conduite, carburant
et total, et `ecart_cents` / `ecart_s` = sans péage − avec péage (négatif : le trajet sans péage coûte moins ou dure moins).

## Carburant et pleins

Profils de véhicules par compte (`/voyages/vehicules`, 50 au plus) : nom, carburant (`gazole`, `sp95`, `sp98`, `e10`, `e85`, `gplc`),
consommation (L/100 km), autonomie (km), classe de péage. Litres = km × consommation / 100. Prix au litre, par ordre de priorité :
prix saisi sur le voyage (`prix_litre_manuel_mil`, source `manuel`), moyenne des stations à moins de 3 km du tracé du jour (`trajet`),
moyenne nationale (`national`), rien (`aucune`, carburant à 0). Seuls les prix de moins de 7 jours comptent. Sans véhicule, le coût
est calculé avec un profil par défaut (SP95-E10, 6,5 L/100 km ; `par_defaut` et `conso_l_100` dans le carburant du jour), sans pleins suggérés.

Pleins suggérés selon l'autonomie, réservoir plein au départ : station la moins chère du couloir entre 55 % et 80 % de l'autonomie
depuis le dernier plein, à défaut la dernière avant 80 %, à défaut un plein « sans station ». Ils sont rangés dans le jour de leur km.

## Coûts

Par jour : péage + carburant + hôtel de la nuit qui termine le jour (prix par nuit × nombre de nuits, saisis à la main avec un lien
facultatif en `https`). `totaux` additionne les jours. Montants en centimes, prix au litre en millièmes d'euro, distances en mètres,
durées en secondes ; `donnees` donne la date du dernier import réussi de chaque source.

## Partage

Le front envoie dans un message privé ou un salon un message texte ordinaire contenant le lien `…#/voyages/partage/<uuid>` ; il
l'affiche en card (aperçu du tracé, étapes, jours, durée, distance, coûts). `GET /voyages/partages/{id}?message={mid}` répond 200
(voyage en lecture seule, sans `vehicule_id`, avec `proprietaire`) seulement si le lecteur voit le message (droits du salon compris),
si le message contient le lien vers ce voyage et si son auteur est le propriétaire du voyage ; sinon 404 `no_share`. Escale ne connaît pas
les messages : il le demande à Estompe par `GET /internal/escale/partages/{message}?lecteur=&voyage=` (`ESCALE_ESTOMPE_URL`, Bearer
`ESCALE_ESTOMPE_TOKEN`, même valeur des deux côtés), qui répond l'auteur du message ou 404. Estompe injoignable : 502
`estompe_unavailable` ; jeton absent d'un côté : 404 `no_share`.
Le destinataire lit l'état du voyage au moment où il l'ouvre.

## Sur la route

Export par jour vers une app GPS (liens d'itinéraire avec étapes, GPX) et feuille de route (heures, arrêts, pauses, pleins, nuit,
grandes routes, coûts) consultable hors ligne : chaque voyage calculé est gardé sur l'appareil. La carte, elle, demande le réseau.

## Sources de données et licences

| Donnée | Source | Licence | Import |
|---|---|---|---|
| Fond de carte, géocodage | Plan IGN, Géoplateforme (`data.geopf.fr`) | Licence Ouverte Etalab 2.0 | aucun, lu par le navigateur |
| Itinéraire | Valhalla sur l'extrait France de Geofabrik | données OpenStreetMap, ODbL | build des tuiles (voir plus bas) |
| Prix des carburants | flux instantané v2, data.economie.gouv.fr | Licence Ouverte | `ESCALE_CARBURANTS_URL`, toutes les heures |
| Marques des stations | [Référentiel de Chiffrex](https://www.data.gouv.fr/datasets/referentiel-des-noms-et-enseignes-de-stations-service-enrichi-par-openstreetmap), d'après OpenStreetMap | ODbL, « Chiffrex » et « © les contributeurs d'OpenStreetMap » à citer | `ESCALE_ENSEIGNES_URL`, toutes les semaines |
| Hébergements | DATAtourisme, export quotidien `datatourisme-place.csv` sur data.gouv.fr | Licence Ouverte Etalab 2.0 | `ESCALE_DATATOURISME_URL`, toutes les semaines |
| Tarifs gare à gare | APRR, data.gouv.fr | à confirmer avec le jeu de données | `ESCALE_PEAGES_TARIFS_URL`, tous les 30 jours |
| Gares de péage | OpenStreetMap (Overpass) | ODbL | `ESCALE_PEAGES_GARES_URL`, tous les 30 jours |
| Radars fixes (zones de danger) | Ministère de l'Intérieur, data.gouv.fr | Licence Ouverte | `ESCALE_RADARS_URL`, toutes les semaines |
| Sens des radars | [Carte des radars](https://www.securite-routiere.gouv.fr/radars/carte-des-radars) de la Sécurité routière | aucune licence affichée ; source et date à citer | `ESCALE_RADARS_FICHES_URL`, avec les radars |
| Sens des radars, secours | Ministère de l'Intérieur en 2018, « Radars automatiques » sur data.gouv.fr | Licence Ouverte 2.0 | aucun, fichier figé dans le dépôt |
| Incidents | Bison Futé, `tipi.bison-fute.gouv.fr`, DATEX II | Licence Ouverte | `ESCALE_BISON_FUTE_URL`, toutes les 5 min |
| Pluie en cours | Open-Meteo | CC BY 4.0, usage non commercial sans clé | aucun, lu à la demande par `ESCALE_METEO_URL` |
| Trafic | [Bison Futé](https://www.data.gouv.fr/datasets/etat-de-circulation-en-temps-reel-sur-le-reseau-national-routier-non-concede), dossiers `TRAFICOLOR-DIR` et `QTV-DIR` | Licence Ouverte 2.0 | aucun, lu à la demande par `ESCALE_TRAFIC_URL` |
| Bornes routières (place des états du trafic) | [Bornage du réseau routier national](https://www.data.gouv.fr/datasets/bornage-du-reseau-routier-national) | Licence Ouverte | aucun, lu à la demande par `ESCALE_REPERES_URL`, gardé 24 h |
| Bornes de recharge | base nationale des IRVE, data.gouv.fr | Licence Ouverte | `ESCALE_BORNES_URL`, tous les jours |
| Parkings hors voirie (environ 800, non exhaustif) | base nationale des lieux de stationnement, transport.data.gouv.fr | ODbL | `ESCALE_PARKINGS_URL`, toutes les semaines |

Imports (`import/`) : un planificateur lancé par `brancher` passe toutes les 5 min ; une source configurée est importée quand son
dernier succès date de plus que sa période et son dernier essai de plus de 15 min (ou de sa période si elle est plus courte). Chaque import remplace toute la table dans une
transaction ; un import sans aucune ligne valide échoue et garde les anciennes données (`voyage_imports.erreur`). Corps bornés
(carburants 64 Mo, DATAtourisme 2 Go, bornes 512 Mo, les autres 32 Mo), gzip et ZIP (première entrée `.csv`) reconnus, redirections publiques suivies.
DATAtourisme (environ 500 Mo) et les bornes (environ 120 Mo) sont lus en flux pendant le téléchargement (30 min au plus) : seules les lignes utiles restent en mémoire,
et une coupure fait échouer l'import au lieu d'enregistrer une table partielle.

- **Carburants** : tableau JSON ; position `geom.lat`/`geom.lon` ou `latitude`/`longitude` divisés par 100 000 ; `<carburant>_prix`
  (point ou virgule) ; date de chaque prix = son `<carburant>_maj`, et la plus récente pour la station. Stations hors de France ignorées.
- **Marques des stations** : CSV, `id_station_officiel` (l'identifiant du flux des prix) et `nom_normalise`. Une station absente du fichier garde un nom vide.
- **DATAtourisme** : CSV (`;` ou `,`), colonnes `Nom_du_POI`, `Latitude`, `Longitude`, `Categories_de_POI`, `Adresse_postale`,
  `Code_postal_et_commune` (`#` remplacé par une espace), `URI_ID_du_POI`, `Contacts_du_POI` (première URL `https://` et premier
  numéro ; l'export data.gouv.fr n'a plus de téléphones). Seuls les lieux portant une catégorie d'hébergement de l'ontologie
  (`Accommodation` et ses sous-classes ; `HotelTrade` et `AccommodationProduct` seuls ne suffisent pas) ou un libellé libre (hôtel,
  gîte, camping, hébergement…) sont gardés ; la catégorie enregistrée est le libellé français du type le plus précis (`TYPES` de
  `import/datatourisme.rs` : Hôtel-restaurant, Hôtel, Chambre d'hôtes, Camping, Aire de camping-car, Gîte ou meublé…). Le JSON-LD n'est pas lu.
- **Tarifs** : CSV avec des colonnes `entrée…`, `sortie…`, `classe 1` (ou `classe1`, `cl1`, `c1`, `prix`, `tarif`) et classes 2 à 5
  si présentes, `reseau` facultatif (`APRR` par défaut). L'URL exacte du CSV APRR sur data.gouv.fr reste à trouver et à confronter à
  ce lecteur ; tant que la variable est vide, tous les péages sont estimés.
- **Gares** : CSV `nom|name`, `lat|@lat|latitude`, `lon|@lon|longitude` ; la sortie CSV d'Overpass est lue telle quelle. Requête des
  barrières de péage de France, à servir depuis un fichier préparé (ou par `https://overpass-api.de/api/interpreter?data=` suivi de la
  requête encodée, lourde pour le serveur public) :

  ```
  [out:csv(::lat,::lon,name;true)][timeout:600];
  area["ISO3166-1"="FR"][admin_level=2]->.fr;
  node["barrier"="toll_booth"](area.fr);
  out;
  ```

## Variables

Lues par `escale-api` dans son `.env`. **Absente** : valeur par défaut ; **vide** : la fonction est coupée.

| Variable | Où | Défaut | Vide |
|---|---|---|---|
| `ESCALE_PORT` | `deploy/dev.env` (`8099`) | `8080` | — |
| `ESCALE_ALLOWED_ORIGINS` | `plbls.env`, `deploy/dev.env` | — | requêtes modifiantes par cookie refusées |
| `ESCALE_ESTOMPE_URL` | `plbls.env` (`http://estompe-api:8080`), `deploy/dev.env` | — | voyages partagés introuvables |
| `ESCALE_ESTOMPE_TOKEN` | Vault `secret/escale` ([`deploy/escale/.env.example`](../../deploy/escale/.env.example)), lu aussi par `estompe-api` | — | voyages partagés introuvables |
| `AEGIS_TOKEN_ESCALE` | Vault `secret/escale` | — | tout refusé |
| `AEGIS_TOKEN_VIRAGE` | Vault `secret/virage` ([`deploy/virage/.env.example`](../../deploy/virage/.env.example)) | — | routes de Virage refusées |
| `VIRAGE_INVITATION_URL` | `plbls.env` | — | pas de carte Virage dans les Paramètres de plbls.fr |
| `ESCALE_VALHALLA_URL` | `plbls.env` (`http://valhalla:8002`), `deploy/dev.env` (`http://127.0.0.1:8002`) | `http://valhalla:8002` | calcul en 501 `no_routing` |
| `ESCALE_VALHALLA_TUILES` | `deploy/dev.env` | `/valhalla/valhalla_tiles.tar` | pas de carte routière à télécharger (503) |
| `ESCALE_PHOTON_URL` | `plbls.env` (`http://photon:2322`) | `http://photon:2322` | pas de magasins dans la recherche de Virage (502) |
| `ESCALE_METEO_URL` | — | `https://api.open-meteo.com` | pluie inconnue |
| `ESCALE_CARBURANTS_URL` | `plbls.env` | flux instantané v2 de data.economie.gouv.fr | pas d'import des prix (source `aucune` sans données) |
| `ESCALE_CARBURANTS_MINUTES` | `plbls.env` | `60` | — |
| `ESCALE_ENSEIGNES_URL` | — | lien stable data.gouv.fr du référentiel de Chiffrex | stations sans marque |
| `ESCALE_DATATOURISME_URL` | `plbls.env` | lien stable data.gouv.fr de `datatourisme-place.csv` | pas d'hébergements |
| `ESCALE_DATATOURISME_HEURES` | `plbls.env` | `168` | — |
| `ESCALE_PEAGES_TARIFS_URL`, `ESCALE_PEAGES_GARES_URL` | `plbls.env` | vides | péages estimés |
| `ESCALE_PEAGES_HEURES` | `plbls.env` | `720` | — |
| `ESCALE_PEAGE_CENTS_KM` | `plbls.env` | `9` | — |
| `ESCALE_RADARS_URL` | — | jeu de données des radars fixes, API de data.gouv.fr | pas de zones de danger |
| `ESCALE_RADARS_FICHES_URL` | — | fiches de la carte officielle des radars | sens de 2018 seulement |
| `GEOPF_URL` | adresse de la Géoplateforme (`plbls.env`) | géocodage de la Géoplateforme | aucun sens nouveau, sauf points cardinaux |
| `ESCALE_BISON_FUTE_URL` | — | évènements du réseau national | pas d'incidents |
| `ESCALE_BORNES_URL`, `ESCALE_PARKINGS_URL` | — | liens stables data.gouv.fr | pas de bornes, pas de parkings |
| `ESCALE_TRAFIC_URL` | — | dossier public de Bison Futé | pas de trafic (source `absente`) |
| `ESCALE_REPERES_URL` | — | bornage du réseau national, lien stable data.gouv.fr | pas de trafic (source `absente`) |

Les périodes vides ou invalides reprennent leur défaut. Le service `valhalla` lit `VALHALLA_TILE_URLS`, `VALHALLA_FORCE_REBUILD`,
`VALHALLA_THREADS` et `VALHALLA_RECONSTRUCTION_JOURS`, interpolées dans le compose avec leurs défauts ([`deploy/README.md`](../../deploy/README.md)).

## Valhalla

Image `ghcr.io/valhalla/valhalla-scripted` 3.9.3, volume `valhalla-data` (`/custom_files`, monté aussi en lecture seule dans `escale-api`), non exposé, joint par `escale-api` seul,
qui ne l'attend pas au démarrage. Premier démarrage : téléchargement du PBF France de Geofabrik puis build des tuiles, limites
administratives et fuseaux horaires (1 à 3 h, 10 à 16 Go de RAM, environ 10 Go de disque ; healthcheck avec 6 h de démarrage).
Rafraîchir : `VALHALLA_RECONSTRUCTION_JOURS` donne l'âge, en jours, à partir duquel la carte est reconstruite, entre 1 h et 2 h UTC (30 par défaut, 0 : jamais). Le build se fait
dans `/custom_files/reconstruction`, en priorité basse, pendant que l'ancienne carte sert encore ; à la fin, elle est remplacée et le conteneur redémarre (quelques secondes
sans itinéraire). Il demande la même mémoire et le même disque que le premier build, en plus du service. Si la mémoire manque, il est tué en premier ; un échec garde
l'ancienne carte et l'essai reprend la nuit suivante. Chaque reconstruction change la version de la carte : Virage retélécharge les tuiles gardées pour le recalcul sans réseau.
À la main, avec coupure pendant tout le build : supprimer le PBF du volume, `VALHALLA_FORCE_REBUILD=True`, redéployer, attendre, remettre `False`.

En dev : profil `escale` de `deploy/docker-compose.dev.yml`, hors `dev-up`, lancé par `just escale-valhalla-dev` (port
`127.0.0.1:8002`, tuiles dans `.dev/valhalla`) ; une région Geofabrik plus petite par `VALHALLA_TILE_URLS`.

## Développement

```sh
just test-escale          # une base jetable par test (TEST_DATABASE_URL, sinon testcontainers), services voisins simulés
just escale-dev-run       # 127.0.0.1:8099, variables de deploy/dev.env
just escale-valhalla-dev  # Valhalla sur 127.0.0.1:8002
```

## Actions manuelles

- Créer `secret/escale` dans Vault (`AEGIS_TOKEN_ESCALE`, `ESCALE_ESTOMPE_TOKEN`), le jeton `escale` chez aegis, le domaine
  `api.plbls.fr/escale` dans le reverse proxy, puis donner `escale:access` aux personnes concernées.

- Premier build Valhalla sur le serveur, puis vérifier qu'il a assez de mémoire libre la nuit pour la reconstruction (sinon `VALHALLA_RECONSTRUCTION_JOURS=0`).
- Trouver l'URL du CSV des tarifs APRR, en vérifier les colonnes, et préparer le CSV des gares (requête Overpass ci-dessus).
- Vérifier les conditions d'usage de la Géoplateforme IGN (volumétrie, attribution).

## Limites

- France seulement ; pas de prix d'hôtel automatique ni de réservation ; pas de guidage pas à pas ni de carte hors ligne ; pas de
  co-édition, de lien public ni de partage des coûts.
- Le trafic ne couvre ni les départementales, ni les rues, ni les autoroutes à péage. Manquent aussi les réseaux dont les stations n'ont pas de position publiée (Lille, Metz et Nancy) et l'Île-de-France, absente du flux.
- Le sens des zones de danger n'est connu ni pour les tourelles, ni quand la direction écrite et la place de l'appareil ne concordent pas ; un appareil retourné sur place garderait l'ancien sens.
- La forme de la réponse `trace_attributes` n'est vérifiée que contre un faux Valhalla ; en cas d'écart, le repli par manœuvres rend
  les péages estimés.
- Le repérage des gares par le nom est approximatif ; les coefficients des classes 2 à 5 sont des hypothèses.
- Éviter autoroutes et ferries est une préférence de Valhalla, pas une garantie.
