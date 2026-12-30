# tirelire

API du suivi des comptes. Fonctionnement : [`docs/tirelire`](../../docs/tirelire/README.md). Routes : [`openapi.yaml`](../../docs/tirelire/openapi.yaml).

## Où regarder

| Sujet | Fichiers |
|---|---|
| Lecture d'un PDF | `extraction.rs` (mots placés), `metriques.rs` (largeurs des polices), `cmb.rs` (relevé du CMB) |
| Banque | `enablebanking.rs` (client), `banque.rs` (liaison, synchronisation) |
| Classement | `classement.rs`, `normalisation.rs`, `naf.rs`, `sirene.rs`, `questions.rs` |
| Calculs, sans base | `periodes.rs`, `depenses.rs`, `abonnements.rs` |
| Nouvelle route | `routes.rs` avec sa garde, et `openapi.yaml` : un test compare les deux |

Toute écriture prend d'abord le verrou de la personne (`personnes::verrouiller`).

## Lancer et tester

```sh
just test-tirelire
just tirelire-dev-run   # 127.0.0.1:8096
```

Aucun vrai relevé dans le dépôt : `tests/fixtures/*.mots` contient des données inventées. Pour essayer de vrais PDF, gardés hors du dépôt :

```sh
TIRELIRE_RELEVES_REELS=<dossier> cargo test -p tirelire releves_reels -- --nocapture
```

Ce test n'affiche que des nombres.
