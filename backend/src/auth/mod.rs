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

/// Atomically claims one login attempt for `email` with a single upsert and counts it; the account locks
/// on the 5th attempt in a 15-minute window. Only attempts 1..=5 of a window may verify the password
/// (later ones, including while locked, keep counting but are refused). Success deletes the row.
async fn claim_attempt(pool: &PgPool, email: &str) -> Result<bool, AppError> {
    let locked = "COALESCE(login_failures.locked_until > now(), false)";
    let reset = format!(
        "(NOT {locked} AND (COALESCE(login_failures.locked_until <= now(), false) \
          OR login_failures.window_started_at <= now() - make_interval(mins => $3)))"
    );
    let new_count = format!("CASE WHEN {reset} THEN 1 ELSE login_failures.count + 1 END");
    let sql = format!(
        "INSERT INTO login_failures (email, count, window_started_at, locked_until) VALUES ($1, 1, now(), NULL) \
         ON CONFLICT (email) DO UPDATE SET \
           count = {new_count}, \
           window_started_at = CASE WHEN {reset} THEN now() ELSE login_failures.window_started_at END, \
           locked_until = CASE WHEN {locked} THEN login_failures.locked_until \
                               WHEN ({new_count}) >= $2 THEN now() + make_interval(mins => $3) ELSE NULL END \
         RETURNING count"
    );
    let (count,): (i32,) = sqlx::query_as(sqlx::AssertSqlSafe(sql)) // sql built only from constants above
        .bind(email)
        .bind(MAX_FAILURES)
        .bind(LOCK_MINUTES)
        .fetch_one(pool)
        .await?;
    Ok(count <= MAX_FAILURES)
}

/// Ok(None) = bad credentials, unknown/inactive user, or locked (indistinguishable to the caller).
pub async fn login(pool: &PgPool, email: &str, password: &str) -> Result<Option<(String, bool)>, AppError> {
    let email = email.trim().to_lowercase();
    if !claim_attempt(pool, &email).await? {
        return Ok(None); // locked: reject without verifying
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
        return Ok(None); // the claim already counted this failure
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

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test(migrations = "./migrations")]
    async fn concurrent_claims_allow_exactly_five(pool: PgPool) {
        let tasks: Vec<_> = (0..10)
            .map(|_| {
                let pool = pool.clone();
                tokio::spawn(async move { claim_attempt(&pool, "fresh@x.com").await.unwrap() })
            })
            .collect();
        let mut allowed = 0;
        for t in tasks {
            allowed += t.await.unwrap() as usize;
        }
        assert_eq!(allowed, 5);
    }
}
