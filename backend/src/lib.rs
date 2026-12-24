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

use axum::{
    extract::{DefaultBodyLimit, MatchedPath, Request},
    middleware::Next,
    response::Response,
    routing::get,
    Json, Router,
};
use sha2::{Digest, Sha256};
use state::AppState;

/// 20 MB file limit + 64 KB multipart overhead.
const BODY_LIMIT: usize = 20 * 1024 * 1024 + 64 * 1024;

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    Sha256::digest(bytes).iter().fold(String::with_capacity(64), |mut s, b| {
        let _ = write!(s, "{b:02x}"); // writing to a String cannot fail
        s
    })
}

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

#[cfg(test)]
mod tests {
    #[test]
    fn sha256_hex_matches_known_vector() {
        assert_eq!(super::sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
