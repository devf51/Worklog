use crate::{auth::{self, CurrentUser, COOKIE}, error::AppError, model::Role, state::AppState};
use axum::{extract::State, http::StatusCode, routing::{get, post}, Json, Router};
use axum_extra::extract::CookieJar;
use serde::Deserialize;

pub fn router() -> Router<AppState> {
    Router::new().route("/api/me", get(me)).route("/api/me/password", post(password))
}

async fn me(State(state): State<AppState>, u: CurrentUser) -> Result<Json<serde_json::Value>, AppError> {
    let (is_manager, pending): (bool, i64) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM users WHERE manager_id = $1 AND active), \
                (SELECT count(*) FROM report_versions v JOIN reports r ON r.id = v.report_id \
                   JOIN users o ON o.id = r.owner_id WHERE o.manager_id = $1 AND v.status = 'pending')",
    )
    .bind(u.actor.id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(serde_json::json!({
        "id": u.actor.id,
        "name": u.name,
        "role": match u.actor.role { Role::Employee => "employee", Role::Hr => "hr" },
        "isManager": is_manager,
        "pendingReviewCount": pending,
        "mustChangePassword": u.must_change_password,
    })))
}

#[derive(Deserialize)]
struct PasswordBody {
    current: String,
    next: String,
}

async fn password(
    State(state): State<AppState>,
    u: CurrentUser,
    jar: CookieJar,
    Json(b): Json<PasswordBody>,
) -> Result<StatusCode, AppError> {
    let token = jar.get(COOKIE).ok_or(AppError::Unauthenticated)?.value();
    auth::change_password(&state.pool, u.actor.id, &b.current, &b.next, token).await?;
    Ok(StatusCode::NO_CONTENT)
}
