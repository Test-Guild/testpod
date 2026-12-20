use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use dashmap::DashMap;
use sqlx::PgPool;
use tokio::sync::broadcast;

use crate::config::Config;
use crate::security::rate_limit::RateLimiter;

#[derive(Default)]
pub struct Metrics {
    pub total_requests: AtomicU64,
    pub total_errors: AtomicU64,
    pub auth_failures: AtomicU64,
    pub active_ws_connections: AtomicU64,
    pub dynamic_mock_hits: AtomicU64,
    pub by_method: DashMap<String, u64>,
    pub by_status: DashMap<u16, u64>,
}

impl Metrics {
    pub fn record(&self, method: &str, status: u16) {
        self.total_requests.fetch_add(1, Ordering::Relaxed);
        if status >= 400 {
            self.total_errors.fetch_add(1, Ordering::Relaxed);
        }
        if status == 401 || status == 403 {
            self.auth_failures.fetch_add(1, Ordering::Relaxed);
        }
        *self.by_method.entry(method.to_string()).or_insert(0) += 1;
        *self.by_status.entry(status).or_insert(0) += 1;
    }
}

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    pub ws_tx: broadcast::Sender<String>,
    pub rate_limiter: Arc<RateLimiter>,
    pub metrics: Arc<Metrics>,
    pub digest_nonces: Arc<DashMap<String, i64>>,
}

impl AppState {
    pub fn new(db: PgPool, config: Config) -> Self {
        let (ws_tx, _) = broadcast::channel(512);
        let rate_limiter = Arc::new(RateLimiter::new(
            config.rate_limit_per_sec,
            config.rate_limit_burst,
        ));
        Self {
            db,
            config: Arc::new(config),
            ws_tx,
            rate_limiter,
            metrics: Arc::new(Metrics::new()),
            digest_nonces: Arc::new(DashMap::new()),
        }
    }
}

impl Metrics {
    pub fn new() -> Self {
        Self::default()
    }
}
