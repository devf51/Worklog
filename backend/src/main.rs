use std::sync::Arc;
use worklog_backend::{app, app_connect_options, prepare_schema, config::Config, state::AppState};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    let config = Config::from_env().unwrap_or_else(|e| panic!("config: {e}"));
    if config.run_migrations {
        // Its own connection, without the statement timeout: building an index on a large table may take longer.
        let pool = sqlx::PgPool::connect(&config.database_url).await.expect("connect database");
        prepare_schema(&pool, true).await.expect("run migrations");
        pool.close().await;
    }
    let options = app_connect_options(config.database_url.parse().expect("DATABASE_URL"));
    let pool = sqlx::PgPool::connect_with(options).await.expect("connect database");
    prepare_schema(&pool, false).await.expect("check schema");
    let listener = tokio::net::TcpListener::bind(config.bind_addr).await.expect("bind");
    tracing::info!("listening on {}", config.bind_addr);
    let app = app(AppState { pool, config: Arc::new(config) });
    axum::serve(listener, app.into_make_service_with_connect_info::<std::net::SocketAddr>()).await.expect("serve");
}
