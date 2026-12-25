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

/// Rows per page of the lists that grow without bound; the next page is `?after=<last row's id>`.
pub const PAGE_SIZE: i64 = 100;

/// Every request but the two uploads (those raise it in routes/reports.rs).
const BODY_LIMIT: usize = 64 * 1024;

/// Applies the migrations, or with `migrate = false` (the restricted app role cannot) checks they were applied.
pub async fn prepare_schema(pool: &sqlx::PgPool, migrate: bool) -> Result<(), String> {
    let migrator = sqlx::migrate!("./migrations");
    if migrate {
        return migrator.run(pool).await.map_err(|e| e.to_string());
    }
    let applied: Option<i64> = sqlx::query_scalar("SELECT max(version) FROM _sqlx_migrations WHERE success")
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;
    let wanted = migrator.iter().map(|m| m.version).max();
    if applied < wanted {
        return Err(format!("database is at migration {applied:?}, this build needs {wanted:?}: run it once as the owner"));
    }
    Ok(())
}

/// How the app (not the migrations) connects: no single statement may run for ever.
pub fn app_connect_options(options: sqlx::postgres::PgConnectOptions) -> sqlx::postgres::PgConnectOptions {
    options.options([("statement_timeout", "30s")])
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
