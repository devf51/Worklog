use std::sync::Arc;
use worklog_backend::{app, config::Config, state::AppState};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    let config = Config::from_env().unwrap_or_else(|e| panic!("config: {e}"));
    let pool = sqlx::PgPool::connect(&config.database_url).await.expect("connect database");
    sqlx::migrate!("./migrations").run(&pool).await.expect("run migrations");
    let listener = tokio::net::TcpListener::bind(config.bind_addr).await.expect("bind");
    tracing::info!("listening on {}", config.bind_addr);
    axum::serve(listener, app(AppState { pool, config: Arc::new(config) })).await.expect("serve");
}
