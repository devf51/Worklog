use crate::{auth::{self, session::{hash_token, SESSION_HOURS}, COOKIE}, error::AppError, state::AppState};
use axum::{extract::State, http::StatusCode, routing::post, Json, Router};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use serde::Deserialize;

pub fn router() -> Router<AppState> {
    Router::new().route("/api/auth/login", post(login)).route("/api/auth/logout", post(logout))
}

#[derive(Deserialize)]
struct LoginBody {
    email: String,
    password: String,
}

fn session_cookie(state: &AppState, token: String) -> Cookie<'static> {
    Cookie::build((COOKIE, token))
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(state.config.cookie_secure)
        .path("/")
        .max_age(time::Duration::hours(SESSION_HOURS))
        .build()
}

async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(b): Json<LoginBody>,
) -> Result<(CookieJar, Json<serde_json::Value>), AppError> {
    let (token, must_change) = auth::login(&state.pool, &b.email, &b.password)
        .await?
        .ok_or_else(|| AppError::Invalid("อีเมลหรือรหัสผ่านไม่ถูกต้อง".into()))?;
    Ok((jar.add(session_cookie(&state, token)), Json(serde_json::json!({ "mustChangePassword": must_change }))))
}

async fn logout(State(state): State<AppState>, jar: CookieJar) -> Result<(CookieJar, StatusCode), AppError> {
    if let Some(c) = jar.get(COOKIE) {
        sqlx::query("DELETE FROM sessions WHERE token_hash = $1").bind(hash_token(c.value())).execute(&state.pool).await?;
    }
    Ok((jar.remove(Cookie::build(COOKIE).path("/")), StatusCode::NO_CONTENT))
}
