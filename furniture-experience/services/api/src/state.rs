use std::{sync::Arc, time::Duration};

use axum::extract::FromRef;
use sqlx::PgPool;

use crate::{ratelimit::RateLimiter, storage::LocalStorage};

/// Fallos de login tolerados por correo y por IP dentro de la ventana.
const LOGIN_MAX_PER_EMAIL: usize = 5;
const LOGIN_MAX_PER_IP: usize = 20;
const LOGIN_WINDOW: Duration = Duration::from_secs(15 * 60);
/// Cotizaciones públicas por IP y ventana; los diseños (guardar/subir foto) tienen un tope mayor.
const QUOTE_MAX_PER_IP: usize = 10;
const DESIGN_MAX_PER_IP: usize = 60;
const PUBLIC_WINDOW: Duration = Duration::from_secs(15 * 60);

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub cookie_secure: bool,
    pub login_by_email: Arc<RateLimiter>,
    pub login_by_ip: Arc<RateLimiter>,
    pub quotes_by_ip: Arc<RateLimiter>,
    pub designs_by_ip: Arc<RateLimiter>,
    pub storage: LocalStorage,
}

impl AppState {
    pub fn new(pool: PgPool, cookie_secure: bool, storage: LocalStorage) -> Self {
        Self {
            pool,
            cookie_secure,
            login_by_email: Arc::new(RateLimiter::new(LOGIN_MAX_PER_EMAIL, LOGIN_WINDOW)),
            login_by_ip: Arc::new(RateLimiter::new(LOGIN_MAX_PER_IP, LOGIN_WINDOW)),
            quotes_by_ip: Arc::new(RateLimiter::new(QUOTE_MAX_PER_IP, PUBLIC_WINDOW)),
            designs_by_ip: Arc::new(RateLimiter::new(DESIGN_MAX_PER_IP, PUBLIC_WINDOW)),
            storage,
        }
    }
}

impl FromRef<AppState> for PgPool {
    fn from_ref(state: &AppState) -> PgPool {
        state.pool.clone()
    }
}
