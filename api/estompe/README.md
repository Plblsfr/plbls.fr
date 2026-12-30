# Estompe, API

Messagerie, vocal, fichiers et administration, en Rust. Architecture et conventions : [`developper.md`](../../docs/estompe/developper.md). Routes : [`openapi.yaml`](../../docs/estompe/openapi.yaml). Évènements : [`realtime.md`](../../docs/estompe/realtime.md).

```mermaid
flowchart LR
  A[estompe-api : binaire] --> B["blocks/* : un crate par fonctionnalité optionnelle"]
  B --> M[block : activation]
  B --> C[core]
  A --> C
  C --> P[(PostgreSQL)]
  C --> F[(Fichiers, DATA_DIR)]
  C -->|sessions| G[security]
  C -->|droits| AE[aegis]
  B --> L[LiveKit, YouTube, Entracte…]
```

## Où regarder

| Sujet | Où |
|---|---|
| Droits d'un compte | `core/src/{identity,permission,garde,catalogue}.rs` |
| Serveurs, rôles, modération | `core/src/{servers,roles,gestion_roles,moderation,audit}.rs` |
| Messages, sondages, mentions, lecture | `core/src/{messages,sondages,mentions,etat_lecture}.rs` |
| Fichiers et limites | `core/src/{fichiers,blob,limites}.rs` |
| Recherche | `core/src/recherche.rs` |
| Temps réel | `core/src/{ws,hub}.rs` |
| Administration, nouveautés | `core/src/{administration,nouveautes}.rs` |
| Statistiques | `core/src/sablier.rs`, `blocks/vocal/src/temps.rs` |
| Journaux | `core/src/journal.rs`, `api/commun/src/journal.rs` |
| Vocal, cinéma, musique, dessin | `blocks/{vocal,regarder-ensemble,musique,draw2gether}` |
| Vidéos et séances | `blocks/videos` |
| Aperçu de lien, carte de badge | `blocks/apercu-liens` |

`regarder-ensemble`, `draw2gether`, `transcription` et `soundboard` ont besoin de `vocal`. Liste de référence : `block_list()` dans `estompe-api/src/main.rs`.

## Règles

**Ordre d'une écriture** : validations, base, évènement, notification, réponse. Une action de modération s'inscrit aussi dans `audit`.

**Une seule instance.** Sessions de cinéma et de musique, parties de dessin, présence et liens signés vivent en mémoire. Un redémarrage les efface.

**Droits**

- `api::Auth` : connecté. `api::ActiveUser` : connecté, actif et autorisé. `administration::Admin` : administrateur.
- Un fichier n'est visible que si `salons::voit_message` l'accepte.
- aegis injoignable : accès refusé, sauf droits connus depuis moins de 10 minutes.

**Appels sortants** : passer par `journal::sortant`, qui masque les secrets. Les corps ne sont écrits que s'ils sont du texte court.

**Liens venus des membres** : passer par le `Fetcher` d'`apercu-liens`, qui refuse les adresses internes.

**Démarrage** : `/healthz` répond aussitôt, `/readyz` quand la base est prête. Les migrations s'appliquent seules. L'API s'arrête si la base manque plus de 60 secondes.

## Ajouter un bloc

Exemple à suivre : `blocks/gifs`. Pour un bloc `mon-bloc` :

1. **Crate** : créer `blocks/mon-bloc/Cargo.toml` (copie de celui de `blocks/gifs` : `name = "estompe-block-mon-bloc"`, `[lints] workspace = true`, dépendances `estompe-core`, `estompe-block` et `axum`, `utoipa`, `utoipa-axum`, `serde`… issues de `[workspace.dependencies]` ; `estompe-core` avec la feature `testutil` en `[dev-dependencies]`). `blocks/*` est déjà un membre du workspace. Une dépendance absente de `[workspace.dependencies]` s'y ajoute d'abord, jamais directement dans le crate.
2. **Déclaration** : ajouter `estompe-block-mon-bloc = { path = "blocks/mon-bloc" }` à `[workspace.dependencies]` de `Cargo.toml`, et `estompe-block-mon-bloc.workspace = true` aux dépendances de `estompe-api/Cargo.toml`. `core` ne doit jamais dépendre d'un bloc (la CI le vérifie).
3. **Code** : `src/lib.rs` expose `pub fn mount(router: OpenApiRouter<AppState>) -> OpenApiRouter<AppState>` qui fusionne les routes du bloc (`router.merge(routes())`). Les routes utilisent les extracteurs du cœur (`api::ActiveUser`, `api::Auth`), `http::{write_json, write_err, decode}` et `state::AppState`. Chaque route est décrite avec `openapi::operation` et `openapi::documenter`, avec les codes de réponse réels. Tout évènement visible par d'autres passe par le hub du cœur. Un bloc qui a besoin d'un autre le déclare dans `needs`.
4. **Enregistrement** : ajouter un `Block { name: "mon-bloc", needs: &[…], mount: estompe_block_mon_bloc::mount }` à `block_list()` dans `estompe-api/src/main.rs` (le nom est celui du dossier et de `web/apps/estompe/blocks/mon-bloc/`), puis mettre à jour le test `les_seize_blocs` et un test « bloc désactivé : routes absentes » sur le modèle de `gifs_absent_quand_le_bloc_est_desactive`.
5. **Variable** : `BLOCK_MON_BLOC` (tirets remplacés par `_`) dans [`plbls.env`](../../plbls.env), section Estompe (`BLOCK_MON_BLOC=true` ; l'image le porte, le compose ne change pas), ainsi que toute variable propre au bloc, lue par `Config` si elle est commune ou par le bloc lui-même.
6. **Documentation** : `docs/estompe/openapi.yaml` (chaque route) et `docs/estompe/realtime.md` (chaque évènement). Le test `openapi_compatible_avec_le_contrat` échoue si le code et ce fichier divergent.
7. **Tests** : dans le module `#[cfg(test)]` de `src/lib.rs`, avec `testutil::postgres()`, `testutil::faux` (gateway et aegis) et les migrations (`db::migrate_embarquees`). Couvrir le cas nominal, le refus de droits, les entrées invalides et l'absence du bloc quand il est désactivé.
8. **Migration** (si le bloc a des tables) : `core/migrations/NNN_nom.sql`, numéro suivant, jamais une migration déjà fusionnée modifiée.
9. **Frontend** : le même nom dans `web/apps/estompe/blocks/registry.ts` et un dossier `web/apps/estompe/blocks/mon-bloc/`.
10. **PR** : `changelog.d/<slug-court>.md`, puis `scripts/check.sh`. Si le bloc remplace une fonctionnalité du cœur, dire ce qui n'a pas été vérifié.

## Développer

```sh
P=$(scripts/estompe/paquets-cargo.sh)
cargo check $P --all-targets   # quelques secondes
cargo test --locked $P         # environ 50 s, avec TEST_DATABASE_URL
```

- `testutil::postgres()` crée une base par test. `testutil::faux` et `faux_aegis` simulent la passerelle et aegis.
- Pour voir les variables dans un débogueur : `--config profile.dev.debug=true`.
- L'image se construit depuis la racine du dépôt, avec les dépendances dans leur propre couche.
