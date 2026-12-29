# Tirelire

Suivi des comptes bancaires de plbls.fr : savoir où part l'argent. Ce document décrit ce qui existe aujourd'hui : l'import des relevés
de compte PDF du Crédit Mutuel de Bretagne (CMB), la liaison d'un compte bancaire par Enable Banking et sa synchronisation, les comptes, les relevés et le détail d'une opération, la suppression d'un relevé,
la liste fixe des catégories, les commerçants déduits des libellés, le classement automatique (corrections de la personne, type
d'opération, code d'activité trouvé dans la base SIRENE), les questions et les corrections, le réglage de période, l'accueil, le détail
d'une catégorie, l'évolution sur 12 périodes et les abonnements détectés.

Logo : [`logo/tirelire.svg`](logo/tirelire.svg).

| Où | Quoi |
|---|---|
| [`api/tirelire`](../../api/tirelire/README.md) | API Rust (axum, sqlx), membre du workspace Cargo, base `tirelire` de PostgreSQL |
| [`openapi.yaml`](openapi.yaml) | routes, vérifiées par un test (chaque route du code y figure, et rien d'autre) |
| [`deploy/tirelire/.env.example`](../../deploy/tirelire/.env.example) | secrets, service `tirelire-api` de [`deploy/tirelire/docker-compose.tirelire-api.yml`](../../deploy/tirelire/docker-compose.tirelire-api.yml) |

La section Tirelire de l'app Estompe (`web/estompe/src/sections/tirelire`, décrite dans [`web/estompe/README.md`](../../web/estompe/README.md))
suit ces routes : accueil d'une période (anneau par catégorie, écarts avec la période précédente), questions une à une, détail d'une
catégorie avec correction, évolution sur 12 périodes, abonnements, import, relevés et réglage des périodes. Tous ses appels et types sont
dans `web/estompe/src/sections/tirelire/api.ts`.

## Permission et cloisonnement

Déclarée à aegis par manifeste (application `tirelire`, renvoyé toutes les 10 minutes), fermée par défaut :

| Permission | Ouvre |
|---|---|
| `tirelire:access` | importer ses relevés, relier sa banque et la synchroniser, voir ses comptes, ses relevés et ses opérations, supprimer un relevé, lire les catégories, répondre aux questions et corriger une catégorie, marquer un commerçant ambigu, régler sa période, voir l'accueil, le détail d'une catégorie, l'évolution et les paiements réguliers |
| `tirelire:bank` | commencer la liaison d'une banque (`POST /bank/links`). À ne donner qu'au responsable tant que le contrat avec Enable Banking n'est pas signé : lui seul peut être lu. Une personne qui a déjà une liaison peut la renouveler sans cette permission |

Chaque route relève de `tirelire:access` ou d'une exception motivée (santé, `GET /me`, pages `/privacy` et `/terms`, retour de la
banque `GET /bank/callback`) : la table des routes l'impose
(`api/tirelire/src/routes.rs`) et un test parcourt toutes les routes (401 sans session ou avec une session invalide, 403 sans la permission).
aegis injoignable : 503 `aegis_unavailable` sur les routes soumises à la permission ; `GET /me` répond quand même, `access` faux.
Sans `AEGIS_TOKEN_TIRELIRE`, tout est refusé.

Authentification : cookie de session du gateway (`__Secure-plbls_sid`) ou `Authorization: Bearer`, vérifié par `GET /auth/me` du gateway
(cache de 30 s). Requête modifiante avec cookie : `Origin` dans `TIRELIRE_ALLOWED_ORIGINS`, sinon 403 `bad_origin`.

Les données sont cloisonnées par personne : chaque ligne des tables `personnes`, `comptes`, `releves`, `commercants`, `operations`,
`liaisons` et `autorisations`
porte le `sub` de son propriétaire, et toute lecture ou modification filtre sur celui de la session ; la catégorie qu'une personne donne
à un commerçant ne sert qu'à elle. Il n'y a ni route d'administration ni partage : un identifiant d'une autre personne répond 404 dans un
chemin, 400 dans un corps. Seule la table `sirene_cache` est commune : elle ne contient que des résultats publics de la base SIRENE.

## Confidentialité

- Le PDF n'est pas conservé : il est lu en mémoire, puis seuls restent en base son empreinte SHA-256, les métadonnées du relevé,
  ses opérations et le rapport de contrôle. La lecture du PDF est faite dans le processus, sans service tiers.
- Des données d'opérations ne sortent du service que vers l'API publique de l'État : le nom et la commune d'un commerçant inconnu (voir
  [Ce que voit l'API de l'État](#ce-que-voit-lapi-de-létat)), jamais un montant, une date, un compte ni l'identité de la personne.
  Enable Banking, lui, transmet à Tirelire les opérations des comptes liés ; il ne reçoit de Tirelire ni opération, ni catégorie.
- Les journaux ne contiennent ni libellé, ni commerçant, ni montant, ni IBAN, ni nom de fichier : un import y laisse le nombre d'opérations et de pages.
  Les lignes non reconnues d'un relevé refusé ne sont rendues qu'à la personne qui l'a envoyé, dans la réponse.
- L'IBAN est chiffré au repos (AES-256-GCM, clé `TIRELIRE_CHIFFREMENT_CLE`) ; un compte reste identifié par une empreinte HMAC-SHA256 de son IBAN, qui sert à l'unicité et aux recherches. Le numéro de compte et le titulaire restent en clair. Ces données ne sont rendues qu'à leur seul propriétaire.
- Une liaison bancaire ne donne qu'un accès en lecture (soldes et opérations) : voir [Ce que voit Enable Banking](#ce-que-voit-enable-banking).
  Les identifiants bancaires ne passent jamais par Tirelire ; la clé privée de l'application ne quitte pas le serveur.

## Import

`POST /statements/import` reçoit un ou plusieurs PDF (`multipart/form-data`, champ `file` répété ; 24 fichiers, 8 Mo par fichier et 32 Mo
par envoi au plus). Chaque fichier est traité indépendamment et reçoit son résultat : `imported`, `already_imported` ou `rejected`. La réponse donne
aussi `questions`, le nombre d'opérations de la personne encore à classer après l'envoi.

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

## Liaison bancaire (Enable Banking)

Une personne peut relier son compte à Tirelire au lieu (ou en plus) d'importer ses relevés : Tirelire lit ses opérations par
[Enable Banking](https://enablebanking.com/docs/api/reference/), prestataire agréé d'information sur les comptes (DSP2), en lecture seule.
Le code est dans `enablebanking.rs` (client) et `banque.rs` (routes, conversion, synchronisation).

### Application et authentification

L'application est enregistrée dans le Control Panel d'Enable Banking (environnement Production), avec pour seule adresse de retour
`https://api.plbls.fr/tirelire/bank/callback` et pour pages légales `https://api.plbls.fr/tirelire/privacy` et `/terms` (servies par
`pages.rs`, contact `TIRELIRE_CONTACT`). Tant qu'aucun contrat n'est signé, elle est activée en mode restreint en y liant ses propres
comptes : seuls ces comptes sont rendus par l'API, les autres sont retirés de la session (une liaison sans compte répond `sans_compte`).

Chaque appel porte un JWT RS256 signé par la clé privée de l'application (`TIRELIRE_ENABLEBANKING_KEY`), en-tête `kid` égal à
l'identifiant de l'application (`TIRELIRE_ENABLEBANKING_APP_ID`), `iss: enablebanking.com`, `aud: api.enablebanking.com`, valable une
heure. Sans ces deux variables, ou avec une clé illisible (journalisé au démarrage), la liaison est désactivée : `GET /bank/links`
répond `enabled: false`, les autres routes de la banque 503 `bank_unavailable`, le reste de Tirelire fonctionne.

### Relier une banque

1. `GET /bank/banks` : banques françaises proposées par Enable Banking pour les particuliers (gardées une heure en mémoire).
2. `POST /bank/links {bank}` : Tirelire crée un `state` aléatoire (256 bits, table `autorisations`, à usage unique, 30 minutes) et
   demande à Enable Banking le lien d'autorisation, pour la lecture des soldes et des opérations, aussi longtemps que la banque
   l'accepte (`maximum_consent_validity`, 180 jours au plus). L'app ouvre ce lien : la personne s'authentifie chez sa banque.
3. La banque renvoie le navigateur vers `GET /bank/callback?code&state`. Le `state` est consommé (inconnu ou expiré : `expiree`).
   Si le navigateur porte une session plbls.fr d'une autre personne, la liaison est refusée (`refus`) : un lien d'autorisation envoyé
   à quelqu'un d'autre ne relie pas ses comptes à la personne qui l'a créé. Sinon le `code` est échangé contre une session
   (`POST /sessions`), enregistrée dans `liaisons`.
4. Chaque compte de la session identifié par un IBAN et tenu en euros est lié ; un compte de même IBAN déjà importé par relevé est le
   même compte (`comptes` est unique par personne et IBAN). Les liaisons précédentes restées sans compte (accès renouvelé) sont
   supprimées et leur session fermée. Une première synchronisation part en tâche de fond, puis le navigateur revient sur
   la page d'import de l'app (`WEB_PUBLIC_URL` suivi de `/#/tirelire/import`) avec `banque=liee` (ou `annulee`, `expiree`, `refus`, `sans_compte`, `erreur`).

L'app web ouvre le lien dans l'onglet ; les apps Windows et Android l'ouvrent dans le navigateur du système, qui revient sur l'app web.

### Synchronisation

`banque::synchroniser` lit, pour chaque compte de la liaison, les opérations d'Enable Banking (`GET /accounts/{uid}/transactions`,
pages suivies par `continuation_key`, 50 au plus) : la première fois avec `strategy=longest` (l'historique le plus long que donne la
banque), ensuite depuis 10 jours avant la date de la dernière synchronisation, pour rattraper les opérations comptabilisées en retard.
Elle tourne toutes les 6 heures en tâche de fond (vérifiée toutes les 10 minutes, sans en-têtes PSU : la plupart des banques
acceptent 4 lectures par jour en l'absence de la personne) et à la demande (`POST /bank/links/{id}/sync`, pas plus d'une fois par
quart d'heure). Elle prend le verrou de la personne, ajoute les nouvelles opérations puis reclasse (`classer_personne`) et réveille la
recherche SIRENE, comme un import.

Une transaction devient une opération ainsi (`banque::convertir`) :

- seules les opérations comptabilisées (`status: BOOK`) en euros sont gardées : ni les opérations en attente, ni les autres devises ;
- montant en centimes depuis la chaîne décimale (`"12.30"`), sens depuis `credit_debit_indicator` (`CRDT`, `DBIT`) ;
- date d'opération : date de comptabilisation, sinon de valeur, sinon de transaction ; date de valeur, sinon date d'opération ;
- libellé : première ligne de `remittance_information` (sinon le nom de la contrepartie, sinon le libellé du code d'opération) ;
  les autres lignes et le nom de la contrepartie (créancier d'un débit, débiteur d'un crédit) sont les détails ; le libellé du code
  d'opération de la banque (`bank_transaction_code.description`) tient lieu de section ;
- type, date d'achat et commerçant brut : lus dans le libellé comme sur un relevé du CMB (`CARTE JJ/MM …`, `PRLV`, `VIR`…) ; une
  opération sans type reconnu qui porte un code de catégorie de commerçant (`merchant_category_code`) est un paiement par carte,
  commerçant pris dans la contrepartie, date d'achat dans `transaction_date` ;
- identifiant (`operations.reference`, unique par compte) : `ref:<entry_reference>` quand la banque en donne un (stable d'une
  session à l'autre), sinon `h:<empreinte>` du jour, du montant, du sens, du libellé et des détails, suivie de `#2`, `#3`… pour des
  opérations identiques d'une même lecture. Relire une période n'ajoute donc rien.

**Le relevé fait foi.** Une opération synchronisée n'est pas ajoutée si sa date tombe dans la période d'un relevé importé du compte
(du lendemain de l'ancien solde à la date d'arrêté) ; avant le premier relevé, entre deux relevés et après le dernier, elle l'est : la
banque comble l'historique que les PDF ne couvrent pas. Importer un relevé supprime les opérations synchronisées de sa période,
remplacées par celles du relevé, contrôlées. Une correction manuelle faite sur une opération synchronisée remplacée est
perdue ; celle d'un commerçant reste.

Le compte garde la plage synchronisée (`synchro_debut`, veille de la plus ancienne opération lue, et `synchro_fin`, date de la
dernière synchronisation) : la vue `couvertures` la réunit aux périodes des relevés pour le calcul des périodes complètes et de
`known_through`.

Session expirée, révoquée ou fermée côté Enable Banking : la liaison passe `expiree` ou `revoquee` avec le code d'erreur, la
synchronisation s'arrête et l'app propose de reconnecter la banque (une nouvelle liaison reprend les mêmes comptes). Limite de la
banque (429, `ASPSP_RATE_LIMIT_EXCEEDED`) ou panne : le code est gardé sur la liaison (`error`), la tâche de fond réessaie à sa
prochaine passe. Supprimer une liaison (`DELETE /bank/links/{id}`) ferme la session chez Enable Banking et arrête la
synchronisation ; les comptes et leurs opérations restent.

### Ce que voit Enable Banking

Enable Banking reçoit de Tirelire la banque choisie, le `state` aléatoire, l'adresse de retour et, à chaque synchronisation,
l'identifiant de session et de compte qu'il a lui-même donnés : jamais l'identité plbls.fr de la personne (pas de `psu_id`), ni ses
catégories ou corrections. Il voit, lui, les comptes et opérations que la banque lui transmet pendant la durée de l'accès.
Les journaux de Tirelire n'en gardent que des nombres (comptes liés, opérations ajoutées) et des codes d'erreur.

## Catégories

Liste fixe, dans le code (`categories.rs`), non modifiable, lue par `GET /categories` et désignée en base par sa clé (contrainte `CHECK`) :

| Genre (`kind`) | Catégories (clé, nom), dans l'ordre d'affichage |
|---|---|
| `depense` | `logement` Logement, `courses` Courses, `restaurants` Restaurants, `transport` Transport, `sante` Santé, `abonnements` Abonnements, `loisirs` Loisirs, `shopping` Shopping, `impots_banque` Impôts et banque, `divers` Divers |
| `revenus` | `revenus` Revenus |
| `epargne` | `epargne` Épargne (virement vers un livret) |

Une opération sans catégorie est « à classer ». Une opération classée garde l'origine de sa catégorie (`category_source`) :
`manuelle`, `commercant`, `type` ou `sirene`.

### Commerçants

Chaque opération reçoit un commerçant ou un tiers (`normalisation.rs`), dont la clé est déduite du commerçant brut d'un paiement par
carte, sinon du libellé : majuscules, accents et ponctuation retirés, mots techniques de tête retirés (`PRLV`, `SEPA`, `VIR`, `INST`,
puis un mot de direction et une civilité pour un virement), nombres et références retirés (un nombre de trois chiffres au plus reste en
tête de nom), formes juridiques et code pays retirés en fin (`SA`, `SAS`, `SARL`, `FR`…). Le nom affiché en est tiré
(`Marche Colline Villeneuve`). Sur un relevé du CMB la ville n'est pas séparable du commerçant : deux villes donnent deux clés.
Un commerçant est créé par personne et par clé, au premier import qui la rencontre.

### Catégorie du commerçant

La personne peut donner une catégorie à un commerçant (`PATCH /merchants/{id}`, ou une réponse « tout ce commerçant ») : elle
s'applique à toutes ses opérations non corrigées à la main (origine `commercant`), sauf si le commerçant est marqué ambigu.
Elle ne sert qu'à cette personne.

### Classement automatique

`classement::classer_personne` reclasse toutes les opérations de la personne, sauf celles classées à la main (`manuelle`), que le
classement ne modifie jamais. Il est appelé à la fin de chaque import, après la suppression d'un relevé, après chaque réponse ou
correction, et quand la recherche SIRENE a trouvé un commerçant. Il est idempotent : relancé sans changement, il n'écrit rien.
Pour chaque opération, la première règle qui s'applique décide :

1. **Commerçant marqué ambigu** par la personne : l'opération garde ce qu'elle a. Une nouvelle opération reste donc à classer
   (une question) ; les opérations déjà classées ne bougent pas.
2. **Correction de la personne** : la catégorie du commerçant (origine `commercant`).
3. **Type d'opération et mots génériques** (`classement::regle_de_type`, origine `type`), cherchés en mots entiers dans le libellé et
   les détails normalisés, dans cet ordre :
   - échéance de prêt (type `echeance_pret`, ou `ECHEANCE PRET` dans le libellé hors carte) → `logement` ;
   - virement émis ou reçu mentionnant `LIVRET`, `LDD`, `LDDS`, `LEP`, `PEL`, `CEL`, `EPARGNE`, ou l'IBAN ou le numéro d'un compte
     de la personne marqué épargne (`comptes.epargne`) → `epargne` ;
   - virement reçu mentionnant `SALAIRE`, `PAIE`, `CAF`, `ALLOCATIONS FAMILIALES`, `POLE EMPLOI`, `FRANCE TRAVAIL`, `RETRAITE`,
     `PENSION`, `CARSAT`, `AGIRC`, `ARRCO`, `PRIME ACTIVITE` ou `INDEMNITES JOURNALIERES` → `revenus` ;
   - hors carte, `DGFIP`, `IMPOT`, `IMPOTS`, `TRESOR PUBLIC`, `FINANCES PUBLIQUES`, `TAXE FONCIERE`, `TAXE HABITATION` ou `AMENDE` → `impots_banque` ;
   - cotisation (type `cotisation`) et, hors carte et hors virement, une opération de la section des frais bancaires ou dont le libellé
     contient `FRAIS`, `COMMISSION`, `AGIOS`, `INTERETS DEBITEURS` ou `COM INTERVENTION` → `impots_banque`.
4. **SIRENE** (origine `sirene`) : le code NAF trouvé pour le commerçant donne la catégorie par la table de `naf.rs`, sauf code ambigu.
5. Sinon l'opération reste à classer : c'est une question.

### Codes NAF

`naf.rs` associe un code NAF rév. 2 (activité principale, `47.11D`) à une catégorie par le plus long préfixe connu : commerce
alimentaire, boulangeries et marchés (`courses`) ; restauration et débits de boissons (`restaurants`) ; transports de voyageurs,
parkings et péages, garages, location de voitures, auto-écoles (`transport`) ; pharmacies, optique, santé humaine, vétérinaires
(`sante`) ; télécoms, télévision payante, logiciels (`abonnements`) ; livres, presse, articles de sport, jouets, cinémas, spectacles,
salles de sport, hébergement, agences de voyage, jeux (`loisirs`) ; habillement, équipement de la maison, bricolage, parfumerie,
bijouterie (`shopping`) ; énergie, eau, déchets, travaux, location et gestion immobilière (`logement`) ; banques, crédit, assurances,
administration (`impots_banque`) ; Poste et coiffure (`divers`).

Codes ambigus : le commerçant reçoit une suggestion (`commercants.suggestion`) et ses opérations deviennent des questions (`naf_ambigu`).

| Code | Activité | Suggestion |
|---|---|---|
| `47.30Z` | stations-service (carburant, mais aussi boutique et lavage) | `transport` |
| `47.26Z` | tabac-presse (tabac, presse, jeux, timbres) | `divers` |
| `47.11F` | hypermarchés (alimentation, mais aussi carburant, équipement, voyages) | `courses` |
| `47.19A`, `47.19B` | grands magasins, bazars et commerces multiples | `shopping` |
| `47.91A`, `47.91B` | vente à distance (dont places de marché en ligne) | `shopping` |
| `47.99A` | vente à domicile | aucune |
| `70.10Z` | sièges sociaux (l'activité réelle est celle des filiales) | aucune |
| `82.99Z` | services aux entreprises divers, dont des intermédiaires de paiement | aucune |

Les supermarchés (`47.11D`) et supérettes (`47.11B`, `47.11C`) restent `courses` : on y achète surtout de l'alimentation. Un code
absent de la table (commerce de gros, agriculture…) est traité comme ambigu, sans suggestion.

### Recherche SIRENE

`sirene.rs` interroge l'API publique Recherche d'entreprises (`GET <TIRELIRE_SIRENE_URL>?q=<nom commune>&page=1&per_page=10`, sans
clé), en tâche de fond, hors de la transaction d'import :

- **Commerçants cherchés** : sans catégorie, sans code NAF, non marqués ambigus, avec au moins une opération à classer payée par
  carte ou prélevée. Jamais le tiers d'un virement (souvent une personne), ni un retrait.
- **Nom et commune** (`sirene::requete`) : tirés de la clé du commerçant. Pour une carte, le dernier mot est la commune, avec les
  mots qui la précèdent quand ils en font partie (`LA ROCHE SUR YON`, `LE MANS`, `ST MALO` écrit `SAINT MALO`) ; `CEDEX`, `FRANCE`
  et les numéros de département sont retirés ; le reste est le nom (60 caractères au plus). Un prélèvement n'envoie que le nom.
- **Trois essais au plus** (`Requete::textes`) : `NOM COMMUNE`, puis le nom sans espaces (`PAIN PANTE BREST` devient
  `PAINPANTE BREST`, les libellés coupant souvent un nom d'un seul mot), puis le nom seul ; on s'arrête au premier établissement retenu.
- **Choix de l'établissement** (`sirene::choisir`) : parmi les résultats dont le nom, le sigle, le nom commercial ou une enseigne
  contient un mot significatif du nom cherché, ou le nom cherché sans espaces (un mot de 4 lettres ou plus est aussi cherché dans les
  noms collés : `PAIN` dans `PAINPANTE`), l'établissement situé dans la commune (ceux qui correspondent à la recherche, puis le siège),
  ouvert de préférence ; à défaut, le siège d'un résultat qui contient tous les mots du nom ; sans commune, le meilleur établissement.
  Un établissement au code 70.10Z (siège social d'un groupe, celui d'une enseigne nationale plutôt que du magasin) n'est gardé qu'en
  dernier recours : on lui préfère tout autre établissement, d'un autre résultat ou d'un autre essai.
  Le code NAF est celui de l'établissement, sinon celui de l'entreprise. Réponse incomplète ou sans établissement retenu : non trouvé.
  La migration `0005_sirene_relance.sql` vide du cache les « non trouvé » et les sièges 70.10Z de la première version, pour qu'ils
  soient re-cherchés.
- **Cache commun** (`sirene_cache`, clé `NOM|COMMUNE`) : un résultat trouvé est gardé ; « non trouvé » aussi, re-tenté après 30 jours.
  Il ne contient que des données publiques, sert à toutes les personnes et est appliqué dès l'import : un commerçant déjà trouvé pour
  quelqu'un est classé tout de suite. Une correction, elle, ne sert qu'à la personne qui l'a faite.
- **Cadence et pannes** : 3 s au plus par requête, 5 requêtes par seconde au plus, 300 commerçants par passe (3 requêtes chacun au plus). Une réponse 429 arrête la passe ;
  une panne, un délai dépassé ou une réponse illisible ne laisse rien en cache : le commerçant sera re-cherché à la passe suivante.
- **Quand** : la tâche est réveillée à la fin de chaque import et tourne aussi toutes les 10 minutes. Le nombre de questions rendu par
  l'import compte donc les opérations des commerçants pas encore cherchés ; ils sont classés quelques secondes plus tard (environ
  0,2 s par commerçant nouveau, 10 s pour 50) et le compteur de l'accueil baisse d'autant. L'import ne dépend jamais de SIRENE.
- `TIRELIRE_SIRENE_URL` vide : recherche désactivée ; seuls les corrections et les règles de type classent.

### Ce que voit l'API de l'État

L'API Recherche d'entreprises (`recherche-entreprises.api.gouv.fr`, service public de l'État) reçoit, pour chaque commerçant nouveau
payé par carte ou prélevé, une requête `GET` dont le seul contenu est le texte `q` : le nom du commerçant normalisé à partir du
relevé, suivi pour une carte de la commune lue à la fin du libellé (par exemple `BOULANGERIE DUPAIN RENNES`), plus `page=1` et
`per_page=10`. Elle ne reçoit ni montant, ni date, ni libellé complet, ni IBAN, ni numéro de compte, ni titulaire, ni tiers d'un
virement, ni identité de la personne (aucun en-tête d'authentification ni cookie) ; la requête part du serveur de Tirelire, pas de
l'appareil de la personne. Grâce au cache commun, un même commerçant n'est demandé qu'une fois pour toutes les personnes (puis une
fois par 30 jours s'il n'a pas été trouvé) : l'API peut apprendre qu'un utilisateur de Tirelire a payé chez ce commerçant, sans savoir
qui, quand ni combien. Les journaux de Tirelire n'en gardent que des nombres (requêtes, trouvés, non trouvés, échecs, personnes reclassées).

### Questions et corrections

`GET /questions` rend les opérations à classer, groupées par commerçant, avec la raison (`ambigu` ; `naf_ambigu` ; `introuvable` :
rien trouvé, pas encore cherché, ou tiers d'un virement ; `sans_commercant`) et une suggestion éventuelle. `questions::nombre` en
donne le nombre (opérations sans catégorie), rendu aussi par l'import et après chaque réponse.

- `POST /questions/{id}` (`{category, scope}`) répond pour l'opération `id` : `scope: operation` (défaut) la classe seule, à la main ;
  `scope: merchant` (« tout ce commerçant ») fait de la catégorie celle du commerçant, retire son marquage ambigu et reclasse ses
  opérations non corrigées à la main.
- `PUT /operations/{id}/category` corrige n'importe quelle opération de la même façon ; `category: null` retire la correction
  (de l'opération, ou du commerçant avec `scope: merchant`) et rend l'opération au classement automatique.
- `PATCH /merchants/{id}` (`{ambiguous?, category?}`) marque un commerçant ambigu ou retire ce marquage, lui donne ou lui retire une catégorie.

Chaque écriture prend le verrou de la personne (`personnes::verrouiller`), puis reclasse ses opérations dans la même transaction.
Un identifiant d'une autre personne répond 404.

## Comptes, relevés et opérations

`GET /accounts` rend les comptes de la personne (banque, IBAN, BIC, numéro, référence, titulaire, compte d'épargne, nombre de relevés),
`GET /statements` ses relevés du plus récent au plus ancien, avec leur rapport de contrôle, `GET /operations?q=` ses opérations par mots du libellé ou du commerçant (sans accents ni casse, 50 au plus), `GET /operations/{id}` une opération,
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
son premier relevé) à celle qui contient `known_through`, la date d'arrêté de son dernier relevé ou de sa dernière synchronisation bancaire, tous comptes confondus. Une période est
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
| à classer (`a_confirmer`) | débits sans catégorie ; un crédit sans catégorie (remboursement ou revenu, on ne sait pas) n'est compté nulle part tant qu'il n'est pas classé |
| dépenses (`total`) | somme des lignes des catégories de dépense et de la ligne « à classer » |
| revenus (`income`) | crédits moins débits classés `revenus`, hors dépenses |
| épargne (`savings`) | débits moins crédits classés `epargne` (un virement vers un livret ajoute, un retrait retire), hors dépenses |
| part (`share_bp`) | part d'une ligne dans les dépenses, en points de base ; arrondie par la méthode du plus fort reste pour que la somme des parts fasse exactement 10 000 ; `null` si les dépenses ne sont pas positives |

Une catégorie dont les remboursements dépassent les débits sur la période garde son montant négatif : la somme des lignes reste égale aux
dépenses telles qu'elles sont définies, et la ligne vient en dernier dans la répartition, avec une part négative. Une catégorie sans
aucune opération sur la période n'est pas listée ; une catégorie dont les crédits annulent exactement les débits l'est, à 0.

- **Accueil** (`GET /summary?period=`, par défaut la période la plus récente) : dépenses de la période, comparées à la période qui
  précède (quel que soit son état ; tant que la période est en cours, `same_day` l'arrête au même jour) et à la moyenne des 3 dernières périodes **complètes** qui la précèdent (moins s'il n'y en a pas 3,
  absente s'il n'y en a aucune), avec l'écart en centimes et en points de base ; répartition par catégorie de dépense triée par montant
  décroissant ; ligne « à classer » à part ; revenus et épargne ; nombre de questions en attente (opérations sans catégorie de la
  personne, toutes périodes confondues) et `known_through`.
- **Détail d'une catégorie** (`GET /summary/categories/{key}?period=`) : les opérations de la catégorie sur la période, de la plus récente
  à la plus ancienne, et leur total, égal à la ligne de l'accueil ; `a_confirmer` donne les débits sans catégorie.
- **Évolution** (`GET /history`) : les 12 dernières périodes, de la plus ancienne à la plus récente, chacune avec ses dépenses, le
  montant de chacune des 10 catégories de dépense (à 0 si besoin), « à classer », revenus et épargne, et ses états `current` et
  `complete` : données brutes, le graphique est choisi par le front.

## Paiements réguliers

`GET /subscriptions` rend les paiements récurrents détectés à la volée (`abonnements.rs`, sans accès à la base ni état enregistré, sans
alerte), sur les débits des 800 jours qui précèdent `known_through`, hors épargne :

- les débits d'un même commerçant sont regroupés par montants proches : un écart d'au plus 2 € ou 10 % du plus grand des deux montants ;
  deux abonnements de montants différents chez un même commerçant sont deux séries ;
- pour un commerçant jamais payé par carte (facture prélevée), une série est d'abord cherchée sur tous ses débits, sans regarder le
  montant : une électricité qui change chaque mois reste mensuelle ;
- les séries d'un commerçant ne sont gardées que si elles couvrent ensemble au moins 8 de ses débits sur 10 depuis leur début :
  supermarché, boulangerie ou restaurant habituel sortent de la liste ;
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
production, à ne pas modifier) puis `0004_v2.sql`, qui supprime toutes ces tables et crée le schéma actuel, complété par
`0005_sirene_relance.sql`, `0006_banque.sql` (liaisons, opérations synchronisées, vue `couvertures`) et `0007_iban_chiffre.sql` (colonnes `iban_chiffre` et `iban_empreinte`) :

| Table | Contenu |
|---|---|
| `personnes` | une ligne par personne : réglage de période (`periode` : `calendaire` par défaut, `jour` ou `paie` ; `jour_debut` de 1 à 28, exigé pour `jour`) |
| `comptes` | un compte par personne et empreinte d'IBAN (`iban_empreinte`), IBAN chiffré dans `iban_chiffre` (la colonne `iban` en clair est supprimée au démarrage, voir « Mise en service ») : banque du premier relevé ou de la liaison (`cmb`, `enablebanking`), BIC, numéro de compte, référence courte, titulaire, nom donné par la banque, compte d'épargne (`epargne`), liaison et identifiant Enable Banking du compte (`uid`), plage synchronisée (`synchro_debut`, `synchro_fin`) |
| `releves` | numéro, année, période (`debut`, `date_arrete`), soldes, totaux, nombre de pages, empreinte SHA-256 du PDF, rapport de contrôle |
| `commercants` | par personne et par clé normalisée (unique) : nom affiché, catégorie, marqué ambigu, catégorie suggérée, code NAF |
| `operations` | relevé, rang et page (absents pour une opération synchronisée, qui a à la place son identifiant `reference`, unique par compte), dates d'opération, de valeur et d'achat, date comptée (calculée), type, section, libellé brut, détails, commerçant brut, montant en centimes (positif) et sens, commerçant, catégorie et origine (`manuelle`, `commercant`, `type`, `sirene`) ; index des opérations à classer |
| `sirene_cache` | commune à toutes les personnes : requête normalisée, trouvé ou non, SIRET, nom, code NAF, commune, date de la recherche |
| `liaisons` | une session Enable Banking par liaison : identifiant de session, banque et pays, fin de validité, état (`active`, `expiree`, `revoquee`), dernière synchronisation et dernier code d'erreur |
| `autorisations` | liaisons commencées : `state` aléatoire, personne, banque, expiration (30 minutes) ; supprimée au retour de la banque |

Une catégorie et son origine sont présentes ou absentes ensemble. Supprimer un relevé supprime ses opérations ; un compte disparaît avec
son dernier relevé ; les commerçants restent (`operations.commercant_id` : `ON DELETE SET NULL`).

## Configuration

| Variable | Rôle |
|---|---|
| `TIRELIRE_PORT` | port d'écoute (8080) |
| `TIRELIRE_ALLOWED_ORIGINS` | origines des fronts (CORS, CSRF) |
| `TIRELIRE_SIRENE_URL` | recherche SIRENE (`https://recherche-entreprises.api.gouv.fr/search` si absente ; vide = désactivée) |
| `AEGIS_TOKEN_TIRELIRE` | jeton de l'application `tirelire` chez aegis (secret) |
| `TIRELIRE_CHIFFREMENT_CLE` | clé de 32 octets en base64 qui chiffre les IBAN (secret, obligatoire) ; la perdre rend les IBAN illisibles |
| `TIRELIRE_ENABLEBANKING_APP_ID`, `TIRELIRE_ENABLEBANKING_KEY` | identifiant de l'application Enable Banking et sa clé privée RSA, en PEM (retours à la ligne écrits `\n`) ou en PEM encodé en base64 (secrets) ; sans les deux, pas de liaison bancaire |
| `TIRELIRE_ENABLEBANKING_URL` | API d'Enable Banking (`https://api.enablebanking.com` si absente) |
| `TIRELIRE_PUBLIC_URL` | adresse publique de l'API ; suivie de `/bank/callback`, c'est l'adresse de retour de la banque, déclarée à l'identique dans l'application Enable Banking |
| `WEB_PUBLIC_URL` | commune : adresse de l'app, où revient le navigateur après la banque |
| `TIRELIRE_CONTACT` | adresse de contact des pages `/privacy` et `/terms` (vide : « l'administrateur de plbls.fr ») |
| `DATABASE_URL`, `DATABASE_USER`, `DATABASE_PASSWORD`, `GATEWAY_URL`, `GATEWAY_INTERNE_URL`, `AEGIS_URL` | communes, voir [`deploy/README.md`](../../deploy/README.md) |

Mise en service : créer la base `tirelire` sur `postgres-main` et le secret `secret/tirelire` de Vault (`AEGIS_TOKEN_TIRELIRE`, lu aussi
par aegis), ajouter [`deploy/tirelire/.env.example`](../../deploy/tirelire/.env.example) à les variables de la stack, donner au
service `tirelire-api` son domaine (port 8080), puis accorder `tirelire:access` dans Administration › accès.
Chiffrement de l'IBAN : générer la clé avec `openssl rand -base64 32`, la mettre dans `secret/tirelire` (`TIRELIRE_CHIFFREMENT_CLE`) avant le déploiement, et en garder une copie hors de Vault. Sans elle, le service refuse de démarrer. Au démarrage, `chiffrement::migrer` chiffre les IBAN déjà en base, puis supprime la colonne `iban` ; l'opération est idempotente.

Liaison bancaire : enregistrer l'application dans le Control Panel d'Enable Banking (Production, adresse de retour et pages ci-dessus),
y lier ses propres comptes pour l'activer en mode restreint, puis mettre son identifiant et sa clé privée dans `secret/tirelire`
(`TIRELIRE_ENABLEBANKING_APP_ID`, `TIRELIRE_ENABLEBANKING_KEY`) et redéployer.
