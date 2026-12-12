//! Connexion PostgreSQL, migrations et mise à niveau des données au démarrage.

pub mod bootstrap;
pub mod defaults;

use std::time::Duration;

use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{PgPool, Postgres, Transaction};

use crate::config::Config;

pub type Tx<'a> = Transaction<'a, Postgres>;

/// Migrations SQL versionnées (`backend/migrations`), embarquées dans le binaire.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

/// Ouvre le pool de connexions.
pub async fn connect(config: &Config) -> Result<PgPool, sqlx::Error> {
    let options: PgConnectOptions = config.database_url.parse()?;
    PgPoolOptions::new()
        .max_connections(config.database_max_connections.max(2))
        .min_connections(1)
        .acquire_timeout(Duration::from_secs(10))
        .idle_timeout(Duration::from_secs(600))
        .connect_with(options.application_name("bces-dispatch-api"))
        .await
}

/// Applique les migrations (toutes additives) puis la mise à niveau des
/// données héritée de l'ancienne API.
pub async fn init(pool: &PgPool) -> anyhow::Result<()> {
    MIGRATOR.run(pool).await?;
    bootstrap::run(pool).await?;
    Ok(())
}
