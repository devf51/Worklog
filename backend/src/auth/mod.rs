pub mod password;
pub mod session;

use crate::{error::AppError, model::{Actor, Role}, state::AppState};
use axum::{extract::FromRequestParts, http::request::Parts};
use axum_extra::extract::CookieJar;
use password::{hash_password, verify_password};
use session::{create_session, hash_token, revoke_all_sessions};
use sqlx::PgPool;
use std::sync::OnceLock;
use uuid::Uuid;

pub const COOKIE: &str = "wl_session";
const MAX_FAILURES: i32 = 5;
const LOCK_MINUTES: i32 = 15;
const MIN_PASSWORD_CHARS: usize = 12;
const ALLOWED_WHEN_MUST_CHANGE: [&str; 3] = ["/api/me", "/api/me/password", "/api/auth/logout"];

pub struct CurrentUser {
    pub actor: Actor,
    pub name: String,
    pub must_change_password: bool,
}

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let jar = CookieJar::from_headers(&parts.headers);
        let token = jar.get(COOKIE).ok_or(AppError::Unauthenticated)?.value().to_string();
        let row: Option<(Uuid, String, Role, bool, bool)> = sqlx::query_as(
            "SELECT u.id, u.name, u.role, u.active, u.must_change_password \
             FROM sessions s JOIN users u ON u.id = s.user_id \
             WHERE s.token_hash = $1 AND s.expires_at > now() AND u.active",
        )
        .bind(hash_token(&token))
        .fetch_optional(&state.pool)
        .await?;
        let (id, name, role, active, must_change_password) = row.ok_or(AppError::Unauthenticated)?;
        if must_change_password && !ALLOWED_WHEN_MUST_CHANGE.contains(&parts.uri.path()) {
            return Err(AppError::MustChangePassword);
        }
        Ok(CurrentUser { actor: Actor { id, role, active }, name, must_change_password })
    }
}

fn dummy_hash() -> &'static str {
    static H: OnceLock<String> = OnceLock::new();
    H.get_or_init(|| hash_password("dummy-password-for-timing"))
}

/// Ok(None) = bad credentials, unknown/inactive user, or locked (indistinguishable to the caller).
pub async fn login(pool: &PgPool, email: &str, password: &str) -> Result<Option<(String, bool)>, AppError> {
    let email = email.trim().to_lowercase();
    let locked: Option<(bool,)> =
        sqlx::query_as("SELECT locked_until > now() FROM login_failures WHERE email = $1 AND locked_until IS NOT NULL")
            .bind(&email)
            .fetch_optional(pool)
            .await?;
    if locked.is_some_and(|(l,)| l) {
        return Ok(None);
    }
    let user: Option<(Uuid, String, bool)> = sqlx::query_as(
        "SELECT id, password_hash, must_change_password FROM users WHERE lower(email) = $1 AND active",
    )
    .bind(&email)
    .fetch_optional(pool)
    .await?;
    // Always verify once so unknown emails cost the same as wrong passwords.
    let phc = user.as_ref().map_or(dummy_hash(), |u| u.1.as_str());
    let ok = verify_password(password, phc) && user.is_some();
    let Some((id, _, must_change)) = user.filter(|_| ok) else {
        // shortcut: no failure timestamp in schema, so the 5 failures are not windowed to 15 min; the counter resets on success or after a lock expires.
        sqlx::query(
            "INSERT INTO login_failures (email, count, locked_until) VALUES ($1, 1, NULL) \
             ON CONFLICT (email) DO UPDATE SET \
               count = CASE WHEN login_failures.locked_until <= now() THEN 1 ELSE login_failures.count + 1 END, \
               locked_until = CASE WHEN (CASE WHEN login_failures.locked_until <= now() THEN 1 ELSE login_failures.count + 1 END) >= $2 \
                              THEN now() + make_interval(mins => $3) ELSE NULL END",
        )
        .bind(&email)
        .bind(MAX_FAILURES)
        .bind(LOCK_MINUTES)
        .execute(pool)
        .await?;
        return Ok(None);
    };
    sqlx::query("DELETE FROM login_failures WHERE email = $1").bind(&email).execute(pool).await?;
    Ok(Some((create_session(pool, id).await?, must_change)))
}

pub async fn change_password(
    pool: &PgPool,
    user_id: Uuid,
    current: &str,
    next: &str,
    keep_token: &str,
) -> Result<(), AppError> {
    let (hash,): (String,) = sqlx::query_as("SELECT password_hash FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(pool)
        .await?;
    if !verify_password(current, &hash) {
        return Err(AppError::WrongCurrent);
    }
    if next.chars().count() < MIN_PASSWORD_CHARS {
        return Err(AppError::PasswordTooShort);
    }
    if next == current {
        return Err(AppError::SameAsOld);
    }
    sqlx::query("UPDATE users SET password_hash = $2, must_change_password = false WHERE id = $1")
        .bind(user_id)
        .bind(hash_password(next))
        .execute(pool)
        .await?;
    revoke_all_sessions(pool, user_id, Some(keep_token)).await
}
