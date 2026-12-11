//! État partagé de l'application, cloné dans chaque handler.

use std::sync::Arc;
use std::time::Duration;

use sqlx::PgPool;
use tokio_util::sync::CancellationToken;

use crate::config::Config;
use crate::services::blood_sheet::BloodSheet;
use crate::services::dispatch::DispatchSync;
use crate::services::google_sheets::GoogleSheets;
use crate::services::storage::Storage;
use crate::websocket::Realtime;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub db: PgPool,
    pub realtime: Arc<Realtime>,
    pub storage: Storage,
    pub http: reqwest::Client,
    pub sheets: GoogleSheets,
    pub blood_sheet: BloodSheet,
    /// Diffusion du snapshot et écritures Google Sheets du Dispatch.
    pub dispatch: DispatchSync,
    /// Réglages de la Tempête automatique modifiés : la tâche se recale.
    pub storm_changed: Arc<tokio::sync::Notify>,
    /// Arrêt de l'application : les tâches de fond s'arrêtent.
    pub shutdown: CancellationToken,
}

impl AppState {
    pub fn new(config: Config, db: PgPool, realtime: Realtime) -> Self {
        let config = Arc::new(config);
        let storage = Storage::new(&config);
        let http = reqwest::Client::builder()
            .user_agent(concat!("bces-dispatch-api/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()
            .expect("client HTTP");
        let sheets = GoogleSheets::new(storage.clone());
        Self {
            config,
            db,
            realtime: Arc::new(realtime),
            storage,
            http,
            sheets,
            blood_sheet: BloodSheet::new(),
            dispatch: DispatchSync::default(),
            storm_changed: Arc::new(tokio::sync::Notify::new()),
            shutdown: CancellationToken::new(),
        }
    }

    /// Lance une tâche sans l'attendre (diffusions après une écriture…).
    pub fn spawn<F>(&self, future: F)
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        tokio::spawn(future);
    }
}
