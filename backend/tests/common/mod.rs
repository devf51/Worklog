#![allow(dead_code)]
use axum::{
    body::Body,
    http::{header, request, Method, Request},
    Router,
};
use sqlx::PgPool;
use std::sync::Arc;
use tower::ServiceExt;
use uuid::Uuid;
use worklog_backend::{app, auth::password::hash_password, config::Config, state::AppState};

pub const ORIGIN: &str = "http://localhost:3000";
pub const PASSWORD: &str = "correct-horse-battery";

pub fn test_state(pool: PgPool) -> AppState {
    let config = Config {
        database_url: String::new(),
        migration_database_url: None,
        bind_addr: "127.0.0.1:8080".parse().unwrap(),
        app_origin: ORIGIN.into(),
        cookie_secure: false,
        trust_proxy: true,
    };
    AppState { pool, config: Arc::new(config) }
}

pub fn test_app(pool: PgPool) -> Router {
    app(test_state(pool))
}

/// Inserts an active user with must_change_password=false. Returns (id, password).
pub async fn seed_user(pool: &PgPool, email: &str, role: &str, manager: Option<Uuid>) -> (Uuid, String) {
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO users (email, name, password_hash, role, manager_id, must_change_password) \
         VALUES ($1, $1, $2, $3, $4, false) RETURNING id",
    )
    .bind(email)
    .bind(hash_password(PASSWORD))
    .bind(role)
    .bind(manager)
    .fetch_one(pool)
    .await
    .unwrap();
    (id, PASSWORD.to_string())
}

/// Logs in and returns the `wl_session=...` cookie pair.
pub async fn login_cookie(app: &Router, email: &str, pw: &str) -> String {
    let res = app
        .clone()
        .oneshot(
            req(Method::POST, "/api/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::json!({ "email": email, "password": pw }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), 200, "login failed");
    let sc = res.headers().get(header::SET_COOKIE).unwrap().to_str().unwrap();
    sc.split(';').next().unwrap().to_string()
}

/// Request builder with the correct Origin header already set.
pub fn req(method: Method, path: &str) -> request::Builder {
    Request::builder().method(method).uri(path).header(header::ORIGIN, ORIGIN)
}
