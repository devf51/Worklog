use axum::{body::{to_bytes, Body}, http::Request};
use sqlx::PgPool;
use std::sync::Arc;
use tower::ServiceExt;
use worklog_backend::{app, config::Config, state::AppState};

#[sqlx::test(migrations = "./migrations")]
async fn health_ok(pool: PgPool) {
    let config = Config {
        database_url: String::new(),
        migration_database_url: None,
        bind_addr: "127.0.0.1:8080".parse().unwrap(),
        app_origin: "http://localhost:3000".into(),
        cookie_secure: false,
        trust_proxy: false,
    };
    let res = app(AppState { pool, config: Arc::new(config) })
        .oneshot(Request::get("/api/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
    let body = to_bytes(res.into_body(), 1024).await.unwrap();
    assert_eq!(&body[..], br#"{"ok":true}"#);
}
