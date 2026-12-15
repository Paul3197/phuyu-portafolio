pub mod auth;
pub mod catalog;
pub mod config;
pub mod designs;
mod error;
mod health;
pub mod inventory;
pub mod quotations;
mod ratelimit;
pub mod seed;
mod state;
pub mod storage;

use std::{path::PathBuf, time::Duration};

use axum::{Router, routing::get};
use sqlx::{PgPool, migrate::Migrator, postgres::PgPoolOptions};
use state::AppState;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

pub static MIGRATOR: Migrator = sqlx::migrate!();

pub fn pool_options() -> PgPoolOptions {
    PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(3))
}

/// `cookie_secure`: atributo `Secure` de la cookie de sesión (true en producción).
/// `upload_dir`: carpeta de archivos subidos, fuera del directorio público.
pub fn app(pool: PgPool, cookie_secure: bool, upload_dir: PathBuf) -> Router {
    Router::new()
        .route("/health", get(health::health))
        .merge(auth::routes())
        .merge(catalog::public_routes())
        .merge(catalog::admin_routes())
        .merge(inventory::admin_routes())
        .merge(designs::routes())
        .merge(quotations::public_routes())
        .merge(quotations::admin_routes())
        .fallback(async || error::ApiError::NotFound)
        .method_not_allowed_fallback(async || error::ApiError::MethodNotAllowed)
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
        .with_state(AppState::new(
            pool,
            cookie_secure,
            storage::LocalStorage::new(upload_dir),
        ))
}
