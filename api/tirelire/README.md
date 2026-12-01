# tirelire

API de Tirelire, suivi des comptes bancaires de plbls.fr : documentation fonctionnelle dans [`docs/tirelire`](../../docs/tirelire/README.md),
routes dans [`openapi.yaml`](../../docs/tirelire/openapi.yaml).

| Module | Rôle |
|---|---|
| `config.rs` | variables `TIRELIRE_*` et communes (valeurs dans [`plbls.env`](../../plbls.env), secrets dans [`deploy/tirelire/.env.example`](../../deploy/tirelire/.env.example)) |
| `routes.rs` | table des routes : chacune a une permission ou une exception motivée ; tests de couverture et de conformité à OpenAPI (dans les deux sens) |
| `garde.rs`, `identite.rs`, `droits.rs` | gateway (`/auth/me`, cookie ou Bearer), aegis (manifeste, `/v1/effective`), CORS et CSRF |
| `etat.rs` | état partagé (configuration, base, aegis, client SIRENE) et tâches de fond : envoi périodique du manifeste, recherche SIRENE (réveillée par `relancer_sirene`) |
| `interne.rs` | santé, disponibilité, `GET /me` |
| `http.rs` | réponses JSON et erreurs `{error, message}` |
| `mots.rs` | mots positionnés d'une page (`Mot`, `Page`), regroupement en lignes, lecture du format texte des fixtures (`lire`) |
| `extraction.rs` | PDF vers mots positionnés (`mots_du_pdf`) : lecture du PDF avec la crate `lopdf`, interprétation des opérateurs de texte du contenu de chaque page (matrices, police, taille, espacements), assemblage des glyphes en mots, texte vertical marqué, plafonds de pages, de glyphes et de contenu décompressé |
| `metriques.rs` | caractères et largeurs des polices standard (Helvetica, Times, Courier) que les relevés n'embarquent pas : nom de glyphe, largeur par police (métriques AFM d'Adobe), table WinAnsi |
| `cmb.rs` | parseur des relevés du Crédit Mutuel de Bretagne (`analyser`), sur les mots positionnés seulement : en-tête, sections, opérations et détails, soldes, totaux, contrôles |
| `import.rs` | `POST /statements/import` : empreinte, lecture hors du fil asynchrone, parseur de chaque banque (`BANQUES`), enregistrement en une transaction (personne, compte, relevé, opérations et leur commerçant), réponse par fichier et nombre d'opérations à confirmer |
| `releves.rs` | `GET /accounts`, `GET /statements`, `DELETE /statements/{id}`, `GET /operations/{id}` ; forme JSON d'une opération (`OPERATION`, `OPERATIONS`) |
| `personnes.rs` | ligne de la personne créée au besoin et verrouillée pour la transaction (`verrouiller`), réglage de période (`reglage`, `regler`) |
| `normalisation.rs` | texte normalisé d'un libellé (`texte`, `contient` en mots entiers) et clé de commerçant ou de tiers d'une opération (`tiers`, `nom`) |
| `categories.rs` | liste fixe des catégories (`CATEGORIES` : clé, nom, genre, rang), validation d'une clé (`valide`, `est_depense`), `GET /categories` |
| `classement.rs` | `classer_personne` : reclassement idempotent des opérations non manuelles d'une personne (commerçant ambigu, catégorie du commerçant, règles de type `regle_de_type`, code NAF) et cache SIRENE appliqué à ses commerçants (`appliquer_cache`) |
| `naf.rs` | table code NAF → catégorie (`TABLE`, plus long préfixe), codes ambigus et leur suggestion (`AMBIGUS`) : `activite`, `categorie`, `suggestion` |
| `sirene.rs` | client de l'API Recherche d'entreprises (`Sirene` : délai, cadence, 429), nom et commune d'un commerçant (`requete`), choix de l'établissement (`choisir`), commerçants à chercher (`candidats`), passe de recherche avec le cache commun (`resoudre`), tâche de fond (`tourner`) |
| `questions.rs` | routes du classement (`routes_classement`, ajoutées à la table de `routes.rs` après celles du socle) : `GET /questions`, `POST /questions/{id}`, `PUT /operations/{id}/category`, `PATCH /merchants/{id}` ; nombre de questions d'une personne (`nombre`) |
| `tableau.rs` | routes des statistiques (`routes_stats`, ajoutées à la table de `routes.rs` après celles du classement) : `GET` et `PUT /settings`, `GET /periods`, `GET /summary`, `GET /summary/categories/{key}`, `GET /history`, `GET /subscriptions` ; lecture des relevés, des opérations agrégées par jour, sens et catégorie, et des débits par commerçant, nombre de questions en attente (`questions::nombre`), puis `periodes.rs`, `depenses.rs` et `abonnements.rs` |
| `periodes.rs` | périodes, sans accès à la base : réglage (`Reglage` : `calendaire`, `jour`, `paie`), jours de paie et découpage (`decouper`), couverture par les relevés et état (`etat` : en cours, complète), identifiant et libellé |
| `depenses.rs` | grandeurs d'une période, sans accès à la base : bilan par catégorie, « à confirmer », revenus et épargne (`bilan`, `bilans`), répartition triée et parts en points de base au plus fort reste (`parts`), moyenne et écarts arrondis |
| `enablebanking.rs` | client de l'API Enable Banking (`EnableBanking`) : JWT RS256 de l'application (`jeton`), lecture de la clé (`cle_privee`), banques, lien d'autorisation, session, transactions (pages suivies), fermeture ; pannes (`Panne` : session finie, limite, refus, réseau) |
| `banque.rs` | liaison bancaire : routes `/bank/…` (banques, liaisons, retour de la banque, synchronisation, suppression), conversion d'une transaction en opération (`convertir`, `lignes`), synchronisation d'une liaison (`synchroniser`, le relevé fait foi) et tâche de fond toutes les 6 heures (`tourner`) |
| `pages.rs` | pages HTML publiques `/privacy` et `/terms`, exigées par Enable Banking |
| `abonnements.rs` | paiements récurrents, sans accès à la base (`detecter`) : regroupement par commerçant et montants proches, séries mensuelles ou annuelles, activité, montant habituel, prochaine échéance, équivalent mensuel |

## Développement

```sh
just test-tirelire      # une base jetable par test (TEST_DATABASE_URL, sinon testcontainers)
just tirelire-dev-run   # 127.0.0.1:8096, variables de deploy/dev.env
```

Aucun PDF dans le dépôt : les fixtures de `tests/fixtures/*.mots` sont des mots positionnés aux données inventées (format décrit en
tête de chaque fichier), et les tests d'API fabriquent leurs PDF à partir d'elles (`testutil::pdf`).
`TIRELIRE_RELEVES_REELS=<dossier hors du dépôt> cargo test -p tirelire releves_reels -- --nocapture` lit chaque PDF du dossier et échoue
si un relevé est refusé ; il n'affiche que des nombres (opérations, pages), jamais un libellé ni un montant. Sans la variable, ce test ne
fait rien.
