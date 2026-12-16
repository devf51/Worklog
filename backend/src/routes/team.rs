use crate::{auth::CurrentUser, error::AppError, reports, state::AppState};
use axum::{extract::{Path, State}, routing::get, Json, Router};
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new().route("/api/team", get(team)).route("/api/team/{id}/reports", get(member_reports))
}

async fn team(State(s): State<AppState>, u: CurrentUser) -> Result<Json<Vec<reports::TeamMember>>, AppError> {
    Ok(Json(reports::list_team(&s.pool, &u.actor).await?))
}

async fn member_reports(State(s): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Vec<reports::ReportRow>>, AppError> {
    Ok(Json(reports::list_team_member_reports(&s.pool, &u.actor, id).await?))
}
