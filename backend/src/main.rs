//! Point d'entrée : configuration, base de données, temps réel, tâches de
//! fond, puis serveur HTTP avec arrêt propre (Ctrl+C, SIGTERM).

use std::net::SocketAddr;
use std::time::Duration;

use anyhow::Context;
use bces_dispatch::config::Config;
use bces_dispatch::state::AppState;
use bces_dispatch::websocket::Realtime;
use bces_dispatch::{app, database, services};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    let config = Config::from_env().context("configuration invalide")?;
    init_tracing(&config);
    // En production (cookie Secure), un secret vide ou d'exemple permettrait
    // de fabriquer une session au nom de n'importe quel compte.
    config.ensure_secure().map_err(anyhow::Error::msg)?;

    tracing::info!("initialisation de la base de données…");
    let db = database::connect(&config)
        .await
        .context("connexion PostgreSQL impossible")?;
    database::init(&db)
        .await
        .context("initialisation de la base de données")?;
    let realtime = Realtime::connect(&config.redis_url).await;

    let addr: SocketAddr = format!("{}:{}", config.host, config.port)
        .parse()
        .context("HOST/PORT invalides")?;
    let state = AppState::new(config, db, realtime);
    let tasks = services::background::spawn_all(&state);
    tracing::info!(
        "démarrage de l'API {} v{} (debug={}) sur http://{addr}",
        state.config.app_name,
        state.config.app_version,
        state.config.debug
    );

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("écoute sur {addr} impossible"))?;
    let shutdown = state.shutdown.clone();
    let router = app::build(state.clone());
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        shutdown_signal().await;
        tracing::info!("arrêt demandé");
        shutdown.cancel();
    })
    .await?;

    state.shutdown.cancel();
    for task in tasks {
        if tokio::time::timeout(Duration::from_secs(5), task)
            .await
            .is_err()
        {
            tracing::warn!("tâche de fond arrêtée après le délai");
        }
    }
    state.db.close().await;
    Ok(())
}

fn init_tracing(config: &Config) {
    let default = if config.debug {
        "debug,sqlx=info,hyper=info"
    } else {
        "info"
    };
    let filter = EnvFilter::try_from_env("RUST_LOG")
        .or_else(|_| {
            EnvFilter::try_new(std::env::var("LOG_LEVEL").unwrap_or_else(|_| default.into()))
        })
        .unwrap_or_else(|_| EnvFilter::new("info"));
    let json = std::env::var("LOG_FORMAT").is_ok_and(|v| v.eq_ignore_ascii_case("json"));
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true);
    if json {
        builder.json().init()
    } else {
        builder.init()
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}
