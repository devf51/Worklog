use crate::{reports, auth::{self, CurrentUser, COOKIE}, error::AppError, model::Role, state::AppState};
use axum::{extract::State, http::StatusCode, routing::{get, post}, Json, Router};
use axum_extra::extract::CookieJar;
use serde::Deserialize;

pub fn router() -> Router<AppState> {
    Router::new().route("/api/me", get(me)).route("/api/me/password", post(password))
}

async fn me(State(state): State<AppState>, u: CurrentUser) -> Result<Json<serde_json::Value>, AppError> {
    let is_manager: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE manager_id = $1 AND active)")
        .bind(u.actor.id)
        .fetch_one(&state.pool)
        .await?;
    let has_manager: bool = sqlx::query_scalar("SELECT manager_id IS NOT NULL FROM users WHERE id = $1")
        .bind(u.actor.id)
        .fetch_one(&state.pool)
        .await?;
    let pending = reports::pending_count(&state.pool, &u.actor).await?;
    Ok(Json(serde_json::json!({
        "id": u.actor.id,
        "name": u.name,
        "role": match u.actor.role { Role::Employee => "employee", Role::Hr => "hr" },
        "isManager": is_manager,
        "hasManager": has_manager,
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
