use std::{collections::BTreeMap, time::Duration};

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::StatusCode,
    response::Response,
};
use futures_util::{TryStreamExt, future::join_all};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{
    AssertSqlSafe, Column, ConnectOptions, Connection, Either, PgConnection, Row, ValueRef,
    postgres::{PgArguments, PgConnectOptions, PgDatabaseError},
    query::QueryScalar,
};

use crate::{
    config::ServeurPostgres,
    etat::AppState,
    http::{corps, erreur, introuvable, invalide, ok},
};

pub(crate) const BASES: &str = "
SELECT coalesce(json_agg(b ORDER BY b.name), '[]') FROM (
  SELECT datname AS name, pg_get_userbyid(datdba) AS owner,
         CASE WHEN has_database_privilege(oid, 'CONNECT') THEN pg_database_size(oid) END AS size
  FROM pg_database WHERE NOT datistemplate AND datallowconn
) b";

const SCHEMAS: &str = "
SELECT coalesce(json_agg(s ORDER BY s.name), '[]') FROM (
  SELECT n.nspname AS name, coalesce((
    SELECT json_agg(t ORDER BY t.name) FROM (
      SELECT c.relname AS name, c.relkind AS kind, greatest(c.reltuples, -1)::bigint AS rows,
             pg_total_relation_size(c.oid) AS size
      FROM pg_class c WHERE c.relnamespace = n.oid AND c.relkind IN ('r', 'p', 'v', 'm', 'f')
    ) t), '[]') AS tables
  FROM pg_namespace n WHERE n.nspname !~ '^pg_' AND n.nspname <> 'information_schema'
) s";

const TABLE: &str = "
SELECT json_build_object(
  'kind', c.relkind,
  'columns', coalesce((
    SELECT json_agg(json_build_object(
      'name', a.attname, 'type', format_type(a.atttypid, a.atttypmod), 'required', a.attnotnull,
      'default', pg_get_expr(d.adbin, d.adrelid), 'computed', a.attgenerated <> '' OR a.attidentity = 'a',
      'automatic', a.attidentity <> ''
    ) ORDER BY a.attnum)
    FROM pg_attribute a LEFT JOIN pg_attrdef d ON d.adrelid = a.attrelid AND d.adnum = a.attnum
    WHERE a.attrelid = c.oid AND a.attnum > 0 AND NOT a.attisdropped), '[]'),
  'key', coalesce((
    SELECT json_agg(a.attname ORDER BY array_position(i.indkey::smallint[], a.attnum))
    FROM pg_index i JOIN pg_attribute a ON a.attrelid = i.indrelid AND a.attnum = ANY(i.indkey)
    WHERE i.indrelid = c.oid AND i.indisprimary), '[]'),
  'indexes', coalesce((
    SELECT json_agg(json_build_object('name', x.relname, 'definition', pg_get_indexdef(i.indexrelid)) ORDER BY x.relname)
    FROM pg_index i JOIN pg_class x ON x.oid = i.indexrelid WHERE i.indrelid = c.oid), '[]'),
  'constraints', coalesce((
    SELECT json_agg(json_build_object('name', k.conname, 'definition', pg_get_constraintdef(k.oid)) ORDER BY k.conname)
    FROM pg_constraint k WHERE k.conrelid = c.oid AND k.contype <> 'n'), '[]')
)
FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
WHERE n.nspname = $1 AND c.relname = $2 AND c.relkind IN ('r', 'p', 'v', 'm', 'f')";

#[derive(Deserialize, Serialize)]
struct Colonne {
    name: String,
    #[serde(rename = "type")]
    genre: String,
    #[serde(flatten)]
    reste: BTreeMap<String, Value>,
}

#[derive(Deserialize, Serialize)]
struct Table {
    columns: Vec<Colonne>,
    key: Vec<String>,
    #[serde(flatten)]
    reste: BTreeMap<String, Value>,
}

#[derive(Default, Serialize)]
struct Resultat {
    columns: Vec<String>,
    rows: Vec<Vec<Option<String>>>,
    more: bool,
    affected: u64,
}

fn nommer(nom: &str) -> String {
    format!("\"{}\"", nom.replace('"', "\"\""))
}

fn sql(state: &AppState, e: &sqlx::Error) -> Response {
    let Some(e) = e
        .as_database_error()
        .and_then(|e| e.try_downcast_ref::<PgDatabaseError>())
    else {
        tracing::warn!("PostgreSQL : {e}");
        return erreur(
            StatusCode::BAD_GATEWAY,
            "postgres_unreachable",
            "Ce serveur PostgreSQL ne répond pas.",
        );
    };
    let message = match e.code() {
        "57014" => format!(
            "Trop long : arrêté après {} secondes.",
            state.config().postgres_secondes
        ),
        "25006" => "En lecture seule, rien ne peut être modifié.".to_string(),
        "55006" => "Des services sont encore connectés à cette base. Arrête-les, puis réessaie."
            .to_string(),
        _ => [Some(e.message()), e.detail(), e.hint()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n"),
    };
    erreur(StatusCode::UNPROCESSABLE_ENTITY, "sql", &message)
}

async fn connecter(
    state: &AppState,
    options: &PgConnectOptions,
    base: &str,
    lecture: bool,
) -> Result<PgConnection, sqlx::Error> {
    let duree = Duration::from_secs(state.config().postgres_secondes);
    let options = options
        .clone()
        .database(base)
        .application_name("taniere")
        .disable_statement_logging()
        .options([
            ("statement_timeout", duree.as_millis().to_string()),
            (
                "default_transaction_read_only",
                if lecture { "on" } else { "off" }.to_string(),
            ),
        ]);
    tokio::time::timeout(duree, options.connect())
        .await
        .map_err(|_| sqlx::Error::PoolTimedOut)?
}

async fn dans<T>(
    state: &AppState,
    serveur: &str,
    base: &str,
    lecture: bool,
    travail: impl AsyncFnOnce(&mut PgConnection) -> Result<T, sqlx::Error>,
) -> Result<T, Response> {
    let s = state
        .config()
        .postgres
        .iter()
        .find(|s| s.nom == serveur)
        .ok_or_else(introuvable)?;
    let mut c = connecter(state, &s.options, base, lecture)
        .await
        .map_err(|e| sql(state, &e))?;
    let r = travail(&mut c).await;
    c.close().await.ok();
    r.map_err(|e| sql(state, &e))
}

async fn bases(state: &AppState, s: &ServeurPostgres) -> Value {
    let lues = async {
        let mut c = connecter(state, &s.options, s.base(), true).await?;
        let r = sqlx::query_scalar::<_, Value>(BASES)
            .fetch_one(&mut c)
            .await;
        c.close().await.ok();
        r
    };
    let (lues, panne) = match lues.await {
        Ok(v) => (v, None),
        Err(e) => {
            tracing::warn!(serveur = %s.nom, "PostgreSQL : {e}");
            let refus = e.as_database_error().map(|e| e.message().to_string());
            (
                json!([]),
                Some(refus.unwrap_or_else(|| "Ce serveur ne répond pas.".into())),
            )
        }
    };
    json!({ "name": s.nom, "base": s.base(), "databases": lues, "error": panne })
}

pub async fn lister(State(state): State<AppState>) -> Response {
    let serveurs = &state.config().postgres;
    ok(&join_all(serveurs.iter().map(|s| bases(&state, s))).await)
}

pub async fn schemas(
    State(state): State<AppState>,
    Path((serveur, base)): Path<(String, String)>,
) -> Result<Response, Response> {
    let lus: Value = dans(&state, &serveur, &base, true, async |c| {
        sqlx::query_scalar(SCHEMAS).fetch_one(c).await
    })
    .await?;
    Ok(ok(&lus))
}

async fn decrire(
    c: &mut PgConnection,
    schema: &str,
    table: &str,
) -> Result<Option<Table>, sqlx::Error> {
    let t: Option<sqlx::types::Json<Table>> = sqlx::query_scalar(TABLE)
        .bind(schema)
        .bind(table)
        .fetch_optional(c)
        .await?;
    Ok(t.map(|t| t.0))
}

type Adresse = Path<(String, String, String, String)>;

pub async fn table(
    State(state): State<AppState>,
    Path((serveur, base, schema, table)): Adresse,
) -> Result<Response, Response> {
    let t = dans(&state, &serveur, &base, true, async |c| {
        decrire(c, &schema, &table).await
    })
    .await?
    .ok_or_else(introuvable)?;
    Ok(ok(&t))
}

#[derive(Deserialize)]
pub struct Filtre {
    #[serde(default)]
    page: u32,
    #[serde(default)]
    sort: String,
    #[serde(default)]
    desc: bool,
    #[serde(default)]
    q: String,
    #[serde(default)]
    key: String,
}

type Lignes = Vec<Vec<Option<String>>>;

pub async fn lignes(
    State(state): State<AppState>,
    Path((serveur, base, schema, table)): Adresse,
    Query(f): Query<Filtre>,
) -> Result<Response, Response> {
    let cfg = state.config();
    let cle: BTreeMap<String, String> = match f.key.as_str() {
        "" => BTreeMap::new(),
        k => corps(k.as_bytes(), "clé invalide")?,
    };
    let entiere = !cle.is_empty();
    let coupe = cfg.postgres_caracteres.min(i32::MAX as u32);
    let taille = i64::from(cfg.postgres_lignes);
    let lues: Option<Result<Lignes, Response>> = dans(&state, &serveur, &base, true, async |c| {
        let Some(t) = decrire(c, &schema, &table).await? else {
            return Ok(None);
        };
        let genre = |nom: &str| t.columns.iter().find(|c| c.name == nom).map(|c| &c.genre);
        if (!f.sort.is_empty() && genre(&f.sort).is_none())
            || cle.keys().any(|k| genre(k).is_none())
        {
            return Ok(Some(Err(invalide("colonne inconnue"))));
        }
        let mut conditions = vec!["true".to_string()];
        conditions.extend(
            cle.keys()
                .enumerate()
                .map(|(i, k)| format!("{} = ${}::text::{}", nommer(k), i + 3, genre(k).unwrap())),
        );
        if !f.q.is_empty() {
            let n = cle.len() + 3;
            conditions.push(format!(
                "({})",
                t.columns
                    .iter()
                    .map(|c| format!("{}::text ILIKE ${n}", nommer(&c.name)))
                    .chain(["false".into()])
                    .collect::<Vec<_>>()
                    .join(" OR ")
            ));
        }
        let sens = if f.desc { "DESC NULLS LAST" } else { "ASC" };
        let tris: Vec<_> = (!f.sort.is_empty())
            .then(|| format!("{} {sens}", nommer(&f.sort)))
            .into_iter()
            .chain(t.key.iter().map(|k| nommer(k)))
            .collect();
        let texte = format!(
            "SELECT ARRAY[{}]::text[] FROM {}.{} WHERE {} {} LIMIT $1 OFFSET $2",
            t.columns
                .iter()
                .map(|c| {
                    let v = format!("{}::text", nommer(&c.name));
                    if entiere || t.key.contains(&c.name) {
                        v
                    } else {
                        format!("CASE WHEN length({v}) > {coupe} THEN left({v}, {coupe}) || '…' ELSE {v} END")
                    }
                })
                .collect::<Vec<_>>()
                .join(", "),
            nommer(&schema),
            nommer(&table),
            conditions.join(" AND "),
            if tris.is_empty() {
                String::new()
            } else {
                format!("ORDER BY {}", tris.join(", "))
            },
        );
        let mut q: QueryScalar<_, Vec<Option<String>>, PgArguments> =
            sqlx::query_scalar(AssertSqlSafe(texte))
                .bind(taille + 1)
                .bind(i64::from(f.page) * taille);
        for v in cle.values() {
            q = q.bind(v);
        }
        if !f.q.is_empty() {
            q = q.bind(commun::sql::contient(&f.q));
        }
        Ok(Some(Ok(q.fetch_all(c).await?)))
    })
    .await?;
    let mut rows = lues.ok_or_else(introuvable)??;
    let suite = rows.len() as i64 > taille;
    rows.truncate(taille as usize);
    Ok(ok(
        &json!({ "rows": rows, "more": suite, "page_size": taille }),
    ))
}

#[derive(Deserialize)]
struct Demande {
    sql: String,
    #[serde(default)]
    write: bool,
}

pub async fn executer(
    State(state): State<AppState>,
    Path((serveur, base)): Path<(String, String)>,
    octets: Bytes,
) -> Result<Response, Response> {
    let d: Demande = corps(&octets, "JSON invalide")?;
    if d.sql.trim().is_empty() {
        return Err(invalide("requête vide"));
    }
    let ordre = d
        .sql
        .split_whitespace()
        .take(2)
        .filter(|m| m.bytes().all(|b| b.is_ascii_alphabetic()))
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase();
    let max = state.config().postgres_lignes as usize;
    let r = dans(&state, &serveur, &base, !d.write, async |c| {
        let mut faits = Vec::new();
        let mut en_cours = Resultat::default();
        let mut suite = sqlx::raw_sql(AssertSqlSafe(d.sql)).fetch_many(c);
        while let Some(e) = suite.try_next().await? {
            match e {
                Either::Left(fin) => {
                    en_cours.affected = fin.rows_affected();
                    faits.push(std::mem::take(&mut en_cours));
                }
                Either::Right(_) if en_cours.rows.len() >= max => {
                    en_cours.more = true;
                    if !d.write {
                        faits.push(en_cours);
                        break;
                    }
                }
                Either::Right(ligne) => {
                    if en_cours.columns.is_empty() {
                        en_cours.columns =
                            ligne.columns().iter().map(|c| c.name().into()).collect();
                    }
                    let valeurs = (0..ligne.len()).map(|i| {
                        let v = ligne.try_get_raw(i)?;
                        let texte = (!v.is_null()).then(|| v.as_str().map(str::to_string));
                        texte.transpose().map_err(sqlx::Error::Decode)
                    });
                    en_cours.rows.push(valeurs.collect::<Result<_, _>>()?);
                }
            }
        }
        Ok(faits)
    })
    .await;
    tracing::info!(%serveur, %base, %ordre, ecriture = d.write, reussi = r.is_ok(), "requête PostgreSQL");
    Ok(ok(&r?))
}
