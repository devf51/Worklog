pub mod access;
pub mod auth;
pub mod config;
pub mod directory;
pub mod error;
pub mod hr;
pub mod model;
pub mod origin;
pub mod pdf;
pub mod reports;
pub mod routes;
pub mod state;

use axum::{extract::DefaultBodyLimit, routing::get, Json, Router};
use state::AppState;

/// 20 MB file limit + 64 KB multipart overhead.
const BODY_LIMIT: usize = 20 * 1024 * 1024 + 64 * 1024;

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(|| async { Json(serde_json::json!({ "ok": true })) }))
        .merge(routes::router())
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .layer(axum::middleware::from_fn_with_state(state.clone(), origin::check_origin))
        .with_state(state)
}
