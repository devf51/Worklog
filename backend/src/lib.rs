pub mod access;
pub mod auth;
pub mod config;
pub mod directory;
pub mod error;
mod hash;
pub mod hr;
pub mod model;
pub mod origin;
pub mod pdf;
pub mod reports;
pub mod routes;
pub mod state;

use axum::{
    extract::{DefaultBodyLimit, MatchedPath, Request},
    middleware::Next,
    response::Response,
    routing::get,
    Json, Router,
};
use state::AppState;

/// 20 MB file limit + 64 KB multipart overhead.
const BODY_LIMIT: usize = 20 * 1024 * 1024 + 64 * 1024;

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(|| async { Json(serde_json::json!({ "ok": true })) }))
        .merge(routes::router())
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .layer(axum::middleware::from_fn_with_state(state.clone(), origin::check_origin))
        .layer(axum::middleware::from_fn(log_request)) // outermost, so refused requests are logged too
        .with_state(state)
}

/// One line per request. The route pattern, never the raw URI: paths carry ids and queries carry names.
async fn log_request(req: Request, next: Next) -> Response {
    let method = req.method().clone();
    let route = req.extensions().get::<MatchedPath>().cloned();
    let started = std::time::Instant::now();
    let res = next.run(req).await;
    tracing::info!(
        %method,
        route = route.as_ref().map_or("unmatched", MatchedPath::as_str),
        status = res.status().as_u16(),
        ms = started.elapsed().as_millis(),
        "request"
    );
    res
}
