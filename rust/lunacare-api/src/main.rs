#![forbid(unsafe_code)]

use lunacare_api::{
    config::EnvConfig,
    db::PgStore,
    health_crypto::HealthCipher,
    routes::{build_router, AppState},
};
use sqlx::postgres::PgPoolOptions;
use std::net::SocketAddr;
use std::path::Path;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = EnvConfig::from_env()?;
    let database_url = config.database_url.clone().ok_or(
        "DATABASE_URL must be configured to start the LunaCare Rust PostgreSQL API server.",
    )?;

    let pool = PgPoolOptions::new()
        .max_connections(15)
        .connect(&database_url)
        .await?;

    let encoded_key = config.health_encryption_key.as_deref()
        .ok_or("HEALTH_ENCRYPTION_KEY must be configured for PostgreSQL health records")?;
    let cipher = HealthCipher::from_base64(encoded_key)?;
    let store = PgStore::with_health_cipher(pool, cipher);

    if std::env::var("AUTO_APPLY_MIGRATIONS").ok().as_deref() == Some("true") {
        let mig_dir =
            std::env::var("MIGRATIONS_DIR").unwrap_or_else(|_| "./database/migrations".to_string());
        store.apply_migrations_from_dir(Path::new(&mig_dir)).await?;
    }

    let app = build_router(AppState::new(config.clone(), store));
    let addr: SocketAddr = format!("{}:{}", config.host, config.port).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!(
        "{{\"event\":\"server.started\",\"host\":\"{}\",\"port\":{},\"env\":\"{}\"}}",
        config.host,
        listener.local_addr()?.port(),
        config.env_mode
    );

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}
