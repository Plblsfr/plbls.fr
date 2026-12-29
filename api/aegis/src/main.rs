use sqlx::postgres::PgPoolOptions;

use aegis::{AppState, MIGRATIONS, settings::Settings, taches};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    commun::journal::initialiser("aegis");

    let settings = Settings::load()?;
    if settings.identity.secret.is_empty() {
        anyhow::bail!("GATEWAY_IDENTITE_SECRET est vide");
    }
    let env = commun::env::Env::charger();
    let db = PgPoolOptions::new()
        .max_connections(commun::env::connexions_max(&env))
        .connect(&settings.database.url)
        .await?;
    MIGRATIONS.run(&db).await?;

    let state = AppState::new(settings, db).await?;
    taches::lancer(state.clone());
    let listener = tokio::net::TcpListener::bind(&state.settings.server.bind).await?;
    tracing::info!("aegis à l'écoute sur {}", state.settings.server.bind);
    axum::serve(listener, state.routeur()).await?;
    Ok(())
}
