pub mod access;
pub mod config;
pub mod error;
pub mod model;
pub mod state;

use axum::{extract::DefaultBodyLimit, routing::get, Json, Router};
use state::AppState;

/// 20 MB file limit + 64 KB multipart overhead.
const BODY_LIMIT: usize = 20 * 1024 * 1024 + 64 * 1024;

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(|| async { Json(serde_json::json!({ "ok": true })) }))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .with_state(state)
}
