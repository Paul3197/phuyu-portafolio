use std::error::Error;

use api::config::Config;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let config = Config::from_env()?;
    let pool = api::pool_options().connect(&config.database_url).await?;
    api::MIGRATOR.run(&pool).await?;
    tracing::info!("PostgreSQL conectado y migraciones al día");

    if std::env::args().nth(1).as_deref() == Some("seed") {
        api::seed::run(&pool).await?;
        let demo = api::seed::run_demo_quotations(&pool).await?;
        tracing::info!(demo, "cotizaciones de ejemplo creadas");
        tracing::info!("seed del catálogo aplicado");
        return Ok(());
    }
    if std::env::args().nth(1).as_deref() == Some("create-admin") {
        // Credenciales solo por entorno: nunca en código ni en argumentos.
        let email = std::env::var("ADMIN_EMAIL").unwrap_or_default();
        let password = std::env::var("ADMIN_PASSWORD").unwrap_or_default();
        api::auth::upsert_admin(&pool, &email, &password)
            .await
            .map_err(|_| "ADMIN_EMAIL/ADMIN_PASSWORD ausentes o no válidos (clave de 12 a 200 caracteres)")?;
        tracing::info!("administrador creado/actualizado");
        return Ok(());
    }
    if !config.cookie_secure {
        tracing::warn!(
            "COOKIE_SECURE=false: la cookie de sesión no lleva Secure (solo desarrollo)"
        );
    }

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", config.port)).await?;
    tracing::info!("API escuchando en http://127.0.0.1:{}", config.port);
    axum::serve(
        listener,
        api::app(pool, config.cookie_secure, config.upload_dir)
            .into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await?;
    Ok(())
}
