use crate::{auth::CurrentUser, error::AppError, hr, reports, state::AppState};
use axum::{extract::{Path, Query, State}, routing::get, Json, Router};
use serde::Deserialize;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new().route("/api/hr/people", get(people)).route("/api/hr/people/{id}/reports", get(person_reports))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PeopleQuery {
    department: Option<Uuid>,
    #[serde(default)]
    include_inactive: bool,
    q: Option<String>,
    after: Option<Uuid>,
}

async fn people(State(s): State<AppState>, u: CurrentUser, Query(q): Query<PeopleQuery>) -> Result<Json<Vec<hr::PersonRow>>, AppError> {
    Ok(Json(hr::list_people(&s.pool, &u.actor, q.department, q.include_inactive, q.q.as_deref(), q.after).await?))
}

async fn person_reports(State(s): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Vec<reports::ReportRow>>, AppError> {
    Ok(Json(reports::list_confirmed_reports_of(&s.pool, &u.actor, id).await?))
}
