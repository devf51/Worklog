use crate::{auth::CurrentUser, error::AppError, reports, state::AppState};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/reviews/pending", get(pending))
        .route("/api/versions/{id}/confirm", post(confirm))
        .route("/api/versions/{id}/reject", post(reject))
}

#[derive(Deserialize)]
struct PageQuery {
    after: Option<Uuid>,
}

async fn pending(State(s): State<AppState>, u: CurrentUser, Query(q): Query<PageQuery>) -> Result<Json<Vec<reports::PendingRow>>, AppError> {
    Ok(Json(reports::list_pending_for(&s.pool, &u.actor, q.after).await?))
}

async fn confirm(State(s): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<StatusCode, AppError> {
    reports::confirm(&s.pool, &u.actor, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct RejectBody {
    comment: String,
}

async fn reject(State(s): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>, Json(b): Json<RejectBody>) -> Result<StatusCode, AppError> {
    reports::reject(&s.pool, &u.actor, id, &b.comment).await?;
    Ok(StatusCode::NO_CONTENT)
}
