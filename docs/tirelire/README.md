# Tirelire

Suivi des comptes bancaires de plbls.fr : savoir où part l'argent. Ce document décrit ce qui existe aujourd'hui : l'import des relevés
de compte PDF du Crédit Mutuel de Bretagne (CMB), les comptes, les relevés et le détail d'une opération, la suppression d'un relevé,
la liste fixe des catégories, les commerçants déduits des libellés et l'application de la catégorie d'un commerçant à ses opérations.

| Où | Quoi |
|---|---|
| [`api/tirelire`](../../api/tirelire/README.md) | API Rust (axum, sqlx), membre du workspace Cargo, base `tirelire` de PostgreSQL |
| [`openapi.yaml`](openapi.yaml) | routes, vérifiées par un test (chaque route du code y figure, et rien d'autre) |
| [`deploy/tirelire/.env.example`](../../deploy/tirelire/.env.example) | secrets, service `tirelire-api` de [`deploy/docker-compose.yml`](../../deploy/docker-compose.yml) |

La section Tirelire de l'app Estompe (`web/estompe/src/sections/tirelire`) a été écrite pour la version précédente de l'API et n'en
suit pas les routes.

## Permission et cloisonnement

Déclarée à aegis par manifeste (application `tirelire`, renvoyé toutes les 10 minutes), fermée par défaut :

| Permission | Ouvre |
|---|---|
| `tirelire:access` | importer ses relevés, voir ses comptes, ses relevés et ses opérations, supprimer un relevé, lire les catégories |

Chaque route relève de cette permission ou d'une exception motivée (santé, `GET /me`) : la table des routes l'impose
(`api/tirelire/src/routes.rs`) et un test parcourt toutes les routes (401 sans session ou avec une session invalide, 403 sans la permission).
aegis injoignable : 503 `aegis_unavailable` sur les routes soumises à la permission ; `GET /me` répond quand même, `access` faux.
Sans `AEGIS_TOKEN_TIRELIRE`, tout est refusé.

Authentification : cookie de session du gateway (`__Secure-plbls_sid`) ou `Authorization: Bearer`, vérifié par `GET /auth/me` du gateway
(cache de 30 s). Requête modifiante avec cookie : `Origin` dans `TIRELIRE_ALLOWED_ORIGINS`, sinon 403 `bad_origin`.

Les données sont cloisonnées par personne : chaque ligne des tables `personnes`, `comptes`, `releves`, `commercants` et `operations`
porte le `sub` de son propriétaire, et toute lecture ou modification filtre sur celui de la session ; la catégorie qu'une personne donne
à un commerçant ne sert qu'à elle. Il n'y a ni route d'administration ni partage : un identifiant d'une autre personne répond 404 dans un
chemin, 400 dans un corps. Seule la table `sirene_cache` est commune : elle ne contient que des résultats publics de la base SIRENE.

## Confidentialité

- Le PDF n'est pas conservé : il est lu en mémoire, puis seuls restent en base son empreinte SHA-256, les métadonnées du relevé,
  ses opérations et le rapport de contrôle. La lecture du PDF est faite dans le processus, sans service tiers.
- Les journaux ne contiennent ni libellé, ni commerçant, ni montant, ni IBAN, ni nom de fichier : un import y laisse le nombre d'opérations et de pages.
  Les lignes non reconnues d'un relevé refusé ne sont rendues qu'à la personne qui l'a envoyé, dans la réponse.
- L'IBAN, le numéro de compte et le titulaire sont en base (ils distinguent les comptes) et rendus à leur seul propriétaire.

## Import

`POST /statements/import` reçoit un ou plusieurs PDF (`multipart/form-data`, champ `file` répété ; 24 fichiers, 8 Mo par fichier et 32 Mo
par envoi au plus). Chaque fichier est traité indépendamment et reçoit son résultat : `imported`, `already_imported` ou `rejected`. La réponse donne
aussi `questions`, le nombre d'opérations de la personne encore à confirmer après l'envoi.

L'import se fait en deux couches :

1. **Extraction** (`extraction.rs`) : le PDF devient, page par page, une liste de mots positionnés (texte, x, y depuis le haut de la
   page, largeur, écriture verticale ou non). Le service interprète lui-même les opérateurs de texte du PDF (lu avec la crate `lopdf`)
   et connaît les largeurs des polices standard, que les relevés n'embarquent pas. Les relevés du CMB placent chaque caractère
   séparément, sans espace : deux caractères forment un même mot quand l'écart entre eux est inférieur à 12 % de la taille de la police.
   Les polices composites sans table `ToUnicode` et le texte des objets externes (`Do`) ne sont pas lus.
2. **Parseur de la banque** : chaque banque a son parseur derrière une même structure d'import (`import::BANQUES`, essayés dans
   l'ordre jusqu'à celui qui reconnaît le format, banque gardée sur le compte) ; le seul aujourd'hui est celui du CMB (`cmb.rs`). Il ne lit que ces mots. Les mots d'une page dont les ordonnées diffèrent de 3 points au plus forment une ligne.

Ce que le parseur lit :

- **En-tête** (au-dessus du tableau de chaque page) : numéro du relevé (`N° 3 - 2025`), date d'arrêté (`Arrêté au …`), titulaire,
  numéro de compte, IBAN et BIC.
- **Tableau** : il commence sous la ligne `Date / Date de Valeur / Opération / Débit / Crédit`, répétée sur chaque page. La position
  de ces titres change d'une page à l'autre : les colonnes sont relues sur chaque page.
- **Soldes** : `ANCIEN SOLDE CRÉDITEUR AU <date>` (ou `DÉBITEUR`, solde alors négatif) et `NOUVEAU SOLDE …`. La période du relevé va
  de la date de l'ancien solde à la date d'arrêté.
- **Sections** : une ligne en majuscules à gauche (`VIREMENTS RECUS`, `VIREMENTS EMIS ET PRELEVEMENTS`, `PAIEMENTS PAR CARTE`,
  `SERVICES ET FRAIS BANCAIRES`, ou tout autre titre de même forme), suivie de `Sous-total : …` ou de `(Suite)` en haut d'une page.
  Le sous-total n'est pas lu ; la section est gardée sur chaque opération.
- **Opérations** : `JJ/MM JJ/MM/AAAA libellé montant`. Le montant est un crédit s'il commence à droite du début du titre
  `Crédit`, un débit sinon, jamais selon la section : un remboursement par carte est un crédit de `PAIEMENTS PAR CARTE`. Les milliers sont séparés par
  une espace (`1 234,56`) ; les montants sont des entiers en centimes. L'année de la date d'opération est celle qui la rapproche
  le plus de la date de valeur.
- **Détails** : les lignes sans date, alignées sur le libellé, sont rattachées à l'opération qui précède, y compris en haut de la page suivante.
- **Types** : `CARTE JJ/MM …` (`carte`, avec la date d'achat et le commerçant brut : le texte qui suit la date, ville comprise, le relevé
  ne les séparant pas), `PRLV …` (`prelevement`), `VIR INST …` (`virement_instantane`), `VIR …` (`virement`), `ECH PRET …`
  (`echeance_pret`), `F COTISATION …` (`cotisation`), sinon `autre`. L'année de la date d'achat est celle qui la rapproche le plus de
  la date d'opération : un achat du 30/12 débité le 02/01/2026 date du 30/12/2025.
- **Fin** : `TOTAL DES OPÉRATIONS DU RELEVÉ` donne le total des débits et celui des crédits, puis vient le nouveau solde ; tout ce qui
  suit est ignoré, comme le texte vertical en marge et les pieds de page.

### Contrôle

Un relevé n'est enregistré que si tout ceci est vrai, sinon il est refusé (`checks_failed`) avec le détail :

- la somme des débits lus égale le total des débits du relevé, de même pour les crédits (`gaps`) ;
- l'ancien solde plus les crédits moins les débits égale le nouveau solde (`gaps`) ;
- aucune ligne du tableau n'est restée non reconnue (`unrecognized_lines`, avec la page) ;
- le numéro du relevé, la date d'arrêté, l'IBAN, les deux soldes, les totaux et l'en-tête du tableau de chaque page ont été trouvés (`missing`).

Le rapport du contrôle d'un relevé accepté est gardé avec lui (`checks`).

### Ré-import

Un relevé est identifié par son compte (IBAN), son numéro, son année et sa date d'arrêté. Renvoyer le même fichier (même empreinte)
ou un autre export du même relevé répond `already_imported` sans rien modifier. Pour réimporter un relevé, le supprimer d'abord.


### Enregistrement

Un relevé accepté est enregistré en une transaction, verrouillée par personne : la personne (créée au premier import), le compte
(créé ou mis à jour : BIC, numéro, référence, titulaire), le relevé et ses opérations, chacune avec son commerçant. Puis la catégorie
de chaque commerçant qui en a une est appliquée à ses opérations (voir ci-dessous). Supprimer un relevé (`DELETE /statements/{id}`)
supprime ses opérations, puis son compte s'il n'en a plus d'autre ; les commerçants et leur catégorie restent et serviront aux imports
suivants.

## Catégories

Liste fixe, dans le code (`categories.rs`), non modifiable, lue par `GET /categories` et désignée en base par sa clé (contrainte `CHECK`) :

| Genre (`kind`) | Catégories (clé, nom), dans l'ordre d'affichage |
|---|---|
| `depense` | `logement` Logement, `courses` Courses, `restaurants` Restaurants, `transport` Transport, `sante` Santé, `abonnements` Abonnements et télécom, `loisirs` Loisirs, `shopping` Shopping, `impots_banque` Impôts et banque, `divers` Divers |
| `revenus` | `revenus` Revenus |
| `epargne` | `epargne` Épargne (virement vers un livret) |

Une opération sans catégorie est « à confirmer ». Une opération classée garde l'origine de sa catégorie (`category_source`) :
`manuelle`, `commercant`, `type` ou `sirene`.

### Commerçants

Chaque opération reçoit un commerçant ou un tiers (`normalisation.rs`), dont la clé est déduite du commerçant brut d'un paiement par
carte, sinon du libellé : majuscules, accents et ponctuation retirés, mots techniques de tête retirés (`PRLV`, `SEPA`, `VIR`, `INST`,
puis un mot de direction et une civilité pour un virement), nombres et références retirés (un nombre de trois chiffres au plus reste en
tête de nom), formes juridiques et code pays retirés en fin (`SA`, `SAS`, `SARL`, `FR`…). Le nom affiché en est tiré
(`Marche Colline Villeneuve`). Sur un relevé du CMB la ville n'est pas séparable du commerçant : deux villes donnent deux clés.
Un commerçant est créé par personne et par clé, au premier import qui la rencontre.

### Catégorie du commerçant

À la fin de chaque import et après chaque suppression de relevé (`classement::classer_personne`), chaque opération de la personne dont
le commerçant a une catégorie prend cette catégorie (origine `commercant`), sauf si le commerçant est marqué ambigu ou si l'opération a
été classée à la main (`manuelle`).

## Comptes, relevés et opérations

`GET /accounts` rend les comptes de la personne (banque, IBAN, BIC, numéro, référence, titulaire, compte d'épargne, nombre de relevés),
`GET /statements` ses relevés du plus récent au plus ancien, avec leur rapport de contrôle, `GET /operations/{id}` une opération,
avec la date à laquelle elle compte (`counted_date` : date d'achat d'un paiement par carte, sinon date d'opération), son commerçant et
sa catégorie.

## Périodes

Chaque personne règle le découpage de ses périodes (`GET` et `PUT /settings`, colonnes `periode` et `jour_debut` de `personnes`) ;
le calcul est fait sans accès à la base dans `periodes.rs`. Une opération compte à sa date comptée (`date_comptee` : date d'achat d'un
paiement par carte, sinon date d'opération).

| Mode | Une période commence |
|---|---|
| `calendaire` (défaut) | le 1er du mois, et finit le dernier jour |
| `jour` | le `start_day` du mois (1 à 28, pour exister dans chaque mois), et finit la veille du même jour du mois suivant |
| `paie` | le jour du plus gros crédit classé `revenus` de chaque mois (à montant égal, le plus tôt), et finit la veille du début suivant |

En mode `paie`, un mois sans revenu reprend le jour de paie du dernier mois qui en a un (ou, avant le premier, celui du premier),
ramené au dernier jour du mois s'il n'y existe pas : un mois de chômage ou un salaire versé en retard ne casse pas le découpage. Deux
débuts à moins de 15 jours d'écart (salaire du 31 janvier, puis du 2 mars, février repris au 28) n'en font qu'un : le jour de paie
détecté l'emporte sur le jour repris. Sans aucun crédit classé `revenus`, le mode `paie` découpe comme le mode `calendaire`.

Les périodes disponibles (`GET /periods`) vont de celle qui contient la première opération de la personne (ou le lendemain du début de
son premier relevé) à celle qui contient `known_through`, la date d'arrêté de son dernier relevé, tous comptes confondus. Une période est
identifiée par sa date de début (`2025-03-01`) ; les routes qui prennent `period` acceptent aussi tout autre jour de la période, ce qui
garde un lien valable après un changement de réglage. Elle est :

- **en cours** (`current`) si elle finit après `known_through` : les relevés suivants la compléteront ;
- **complète** (`complete`) si elle n'est pas en cours et que les relevés de la personne la couvrent sans trou (un relevé couvre du
  lendemain de son ancien solde à sa date d'arrêté, les opérations du jour de l'ancien solde étant sur le relevé précédent) ;
- **partielle** sinon (relevé manquant, début de l'historique).

## Accueil, détail et évolution

Grandeurs d'une période (`depenses.rs`, sans accès à la base ; montants en centimes) :

| Grandeur | Définition |
|---|---|
| ligne d'une catégorie de dépense | débits moins crédits de la catégorie : un remboursement est déduit de la catégorie de son achat |
| à confirmer (`a_confirmer`) | débits sans catégorie ; un crédit sans catégorie (remboursement ou revenu, on ne sait pas) n'est compté nulle part tant qu'il n'est pas classé |
| dépenses (`total`) | somme des lignes des catégories de dépense et de la ligne « à confirmer » |
| revenus (`income`) | crédits moins débits classés `revenus`, hors dépenses |
| épargne (`savings`) | débits moins crédits classés `epargne` (un virement vers un livret ajoute, un retrait retire), hors dépenses |
| part (`share_bp`) | part d'une ligne dans les dépenses, en points de base ; arrondie par la méthode du plus fort reste pour que la somme des parts fasse exactement 10 000 ; `null` si les dépenses ne sont pas positives |

Une catégorie dont les remboursements dépassent les débits sur la période garde son montant négatif : la somme des lignes reste égale aux
dépenses telles qu'elles sont définies, et la ligne vient en dernier dans la répartition, avec une part négative. Une catégorie sans
aucune opération sur la période n'est pas listée ; une catégorie dont les crédits annulent exactement les débits l'est, à 0.

- **Accueil** (`GET /summary?period=`, par défaut la période la plus récente) : dépenses de la période, comparées à la période qui
  précède (quel que soit son état) et à la moyenne des 3 dernières périodes **complètes** qui la précèdent (moins s'il n'y en a pas 3,
  absente s'il n'y en a aucune), avec l'écart en centimes et en points de base ; répartition par catégorie de dépense triée par montant
  décroissant ; ligne « à confirmer » à part ; revenus et épargne ; nombre de questions en attente (opérations sans catégorie de la
  personne, toutes périodes confondues) et `known_through`.
- **Détail d'une catégorie** (`GET /summary/categories/{key}?period=`) : les opérations de la catégorie sur la période, de la plus récente
  à la plus ancienne, et leur total, égal à la ligne de l'accueil ; `a_confirmer` donne les débits sans catégorie.
- **Évolution** (`GET /history`) : les 12 dernières périodes, de la plus ancienne à la plus récente, chacune avec ses dépenses, le
  montant de chacune des 10 catégories de dépense (à 0 si besoin), « à confirmer », revenus et épargne, et ses états `current` et
  `complete` : données brutes, le graphique est choisi par le front.

## Abonnements

`GET /subscriptions` rend les paiements récurrents détectés à la volée (`abonnements.rs`, sans accès à la base ni état enregistré, sans
alerte), sur les débits des 800 jours qui précèdent `known_through`, hors épargne :

- les débits d'un même commerçant sont regroupés par montants proches : un écart d'au plus 2 € ou 10 % du plus grand des deux montants ;
  deux abonnements de montants différents chez un même commerçant sont deux séries ;
- dans chaque groupe, une série est cherchée en remontant depuis l'occurrence la plus récente, chaque fois vers l'occurrence précédente
  la plus proche de la cadence : **mensuelle** (au moins 3 occurrences espacées de 25 à 35 jours), sinon **annuelle** (au moins 2,
  espacées de 350 à 380 jours) ; un achat isolé de même montant chez le même commerçant ne rompt pas la série ;
- la série est **encore active** si sa dernière occurrence date d'au plus 1,5 cadence avant `known_through` (45 jours, 547 jours) ;
  sinon l'abonnement est considéré comme arrêté et n'est pas rendu.

Pour chacun : nom et catégorie du commerçant (celle de la dernière occurrence), montant habituel (médiane des 3 dernières occurrences,
moyenne arrondie des deux s'il n'y en a que 2 : suit une hausse de prix dès la deuxième occurrence et ignore une occurrence isolée),
cadence, nombre d'occurrences, première et dernière, prochaine échéance estimée (dernière occurrence plus un mois ou un an) et équivalent
mensuel (montant, ou montant ÷ 12 arrondi pour un annuel) ; le total mensuel est la somme de ces équivalents.

## Données

Migrations `api/tirelire/migrations/` : `0001_tirelire.sql` à `0003_recurrents.sql` (schéma de la version précédente, déjà appliqué en
production, à ne pas modifier) puis `0004_v2.sql`, qui supprime toutes ces tables et crée le schéma actuel :

| Table | Contenu |
|---|---|
| `personnes` | une ligne par personne : réglage de période (`periode` : `calendaire` par défaut, `jour` ou `paie` ; `jour_debut` de 1 à 28, exigé pour `jour`) |
| `comptes` | un compte par personne, banque (`cmb`) et IBAN : BIC, numéro de compte, référence courte, titulaire, compte d'épargne (`epargne`) |
| `releves` | numéro, année, période (`debut`, `date_arrete`), soldes, totaux, nombre de pages, empreinte SHA-256 du PDF, rapport de contrôle |
| `commercants` | par personne et par clé normalisée (unique) : nom affiché, catégorie, marqué ambigu, catégorie suggérée, code NAF |
| `operations` | rang dans le relevé, page, dates d'opération, de valeur et d'achat, date comptée (calculée), type, section, libellé brut, détails, commerçant brut, montant en centimes (positif) et sens, commerçant, catégorie et origine (`manuelle`, `commercant`, `type`, `sirene`) ; index des opérations à confirmer |
| `sirene_cache` | commune à toutes les personnes : requête normalisée, trouvé ou non, SIRET, nom, code NAF, commune, date de la recherche |

Une catégorie et son origine sont présentes ou absentes ensemble. Supprimer un relevé supprime ses opérations ; un compte disparaît avec
son dernier relevé ; les commerçants restent (`operations.commercant_id` : `ON DELETE SET NULL`).

## Configuration

| Variable | Rôle |
|---|---|
| `TIRELIRE_PORT` | port d'écoute (8080) |
| `TIRELIRE_ALLOWED_ORIGINS` | origines des fronts (CORS, CSRF) |
| `AEGIS_TOKEN_TIRELIRE` | jeton de l'application `tirelire` chez aegis (secret) |
| `DATABASE_URL`, `DATABASE_USER`, `DATABASE_PASSWORD`, `GATEWAY_URL`, `GATEWAY_INTERNE_URL`, `AEGIS_URL` | communes, voir [`deploy/README.md`](../../deploy/README.md) |

Mise en service : créer la base `tirelire` sur `postgres-main` et le secret `secret/tirelire` de Vault (`AEGIS_TOKEN_TIRELIRE`, lu aussi
par aegis), ajouter [`deploy/tirelire/.env.example`](../../deploy/tirelire/.env.example) à l'onglet Environment de la stack, donner au
service `tirelire-api` son domaine (port 8080), puis accorder `tirelire:access` dans Administration › accès.
