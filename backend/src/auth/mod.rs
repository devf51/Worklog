pub mod password;
pub mod session;

use crate::{error::AppError, model::{Actor, Role}, state::AppState};
use axum::{extract::FromRequestParts, http::request::Parts};
use axum_extra::extract::CookieJar;
use password::{hash_blocking, hash_password, verify_blocking, MAX_PASSWORD_BYTES};
use session::{create_session_for_hash, hash_token, revoke_all_sessions};
use sqlx::PgPool;
use std::sync::{atomic::{AtomicI64, Ordering}, OnceLock};
use uuid::Uuid;

pub const COOKIE: &str = "wl_session";
const MAX_FAILURES: i32 = 5;
/// Failures per account across all addresses; keeps one address from locking the owner out while still capping spread-out guessing.
const MAX_FAILURES_ANY_ADDRESS: i32 = 50;
const LOCK_MINUTES: i32 = 15;
const MIN_PASSWORD_CHARS: usize = 12;
const MAX_EMAIL_BYTES: usize = 254;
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

macro_rules! claim_locked {
    () => {
        "COALESCE(login_failures.locked_until > now(), false)"
    };
}
/// True when the old window or lock is over, so counting starts again.
macro_rules! claim_reset {
    () => {
        concat!(
            "(NOT ", claim_locked!(), " AND (COALESCE(login_failures.locked_until <= now(), false) ",
            "OR login_failures.window_started_at <= now() - make_interval(mins => $3)))"
        )
    };
}
macro_rules! claim_new_count {
    () => {
        concat!("CASE WHEN ", claim_reset!(), " THEN 1 ELSE login_failures.count + 1 END")
    };
}
const CLAIM_SQL: &str = concat!(
    "INSERT INTO login_failures (email, count, window_started_at, locked_until) VALUES ($1, 1, now(), NULL) ",
    "ON CONFLICT (email) DO UPDATE SET count = ", claim_new_count!(), ", ",
    "window_started_at = CASE WHEN ", claim_reset!(), " THEN now() ELSE login_failures.window_started_at END, ",
    "locked_until = CASE WHEN ", claim_locked!(), " THEN login_failures.locked_until ",
    "WHEN (", claim_new_count!(), ") >= $2 THEN now() + make_interval(mins => $3) ELSE NULL END ",
    "RETURNING count"
);

/// Atomically claims one attempt for `key` with a single upsert and counts it; the key locks
/// on the `max`-th attempt in a 15-minute window. Only attempts 1..=max of a window may verify the password
/// (later ones, including while locked, keep counting but are refused). Success deletes the row.
async fn claim_attempt(pool: &PgPool, email: &str, max: i32) -> Result<bool, AppError> {
    let (count,): (i32,) = sqlx::query_as(CLAIM_SQL)
        .bind(email)
        .bind(max)
        .bind(LOCK_MINUTES)
        .fetch_one(pool)
        .await?;
    Ok(count <= max)
}

/// Drops counters whose window and lock are over. Per-address keys make the table grow with attackers, so login
/// calls this at most once a minute per process (shortcut: a table scan, fine until login_failures reaches millions of rows).
pub async fn purge_stale_failures(pool: &PgPool) -> Result<(), AppError> {
    sqlx::query(
        "DELETE FROM login_failures WHERE (locked_until IS NULL OR locked_until <= now()) \
         AND COALESCE(window_started_at, '-infinity') <= now() - make_interval(mins => $1)",
    )
    .bind(LOCK_MINUTES)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn purge_expired_sessions(pool: &PgPool) -> Result<(), AppError> {
    sqlx::query("DELETE FROM sessions WHERE expires_at <= now()").execute(pool).await?;
    Ok(())
}

async fn purge_occasionally(pool: &PgPool) {
    static LAST: AtomicI64 = AtomicI64::new(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let last = LAST.load(Ordering::Relaxed);
    if now - last >= 60 && LAST.compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed).is_ok()
    {
        if let Err(e) = purge_stale_failures(pool).await {
            tracing::warn!("purge login_failures: {e}");
        }
        if let Err(e) = purge_expired_sessions(pool).await {
            tracing::warn!("purge sessions: {e}");
        }
    }
}

/// Ok(None) = bad credentials, unknown/inactive user, locked, or oversized input (indistinguishable to the caller).
pub async fn login(pool: &PgPool, email: &str, password: &str, ip: &str) -> Result<Option<(String, bool)>, AppError> {
    let email = email.trim().to_lowercase();
    if email.len() > MAX_EMAIL_BYTES || password.len() > MAX_PASSWORD_BYTES {
        return Ok(None); // refused before any hashing or counting
    }
    let user: Option<(Uuid, String, bool)> = sqlx::query_as(
        "SELECT id, password_hash, must_change_password FROM users WHERE lower(email) = $1 AND active",
    )
    .bind(&email)
    .fetch_optional(pool)
    .await?;
    let Some((id, phc, must_change)) = user else {
        // Unknown emails cost the same Argon2 run but leave no login_failures row, so the table is bounded by the user count.
        verify_blocking(password.to_string(), dummy_hash().to_string()).await;
        return Ok(None);
    };
    purge_occasionally(pool).await;
    // Two counters: this address (5) and the account as a whole (50). The address counter goes first, so an address that is
    // already locked cannot keep burning the account-wide one.
    let per_address = format!("{email}|{ip}");
    if !claim_attempt(pool, &per_address, MAX_FAILURES).await? || !claim_attempt(pool, &email, MAX_FAILURES_ANY_ADDRESS).await? {
        return Ok(None); // locked: reject without verifying
    }
    if !verify_blocking(password.to_string(), phc.clone()).await {
        return Ok(None); // the claims already counted this failure
    }
    sqlx::query("DELETE FROM login_failures WHERE email = $1").bind(&per_address).execute(pool).await?;
    Ok(create_session_for_hash(pool, id, &phc).await?.map(|t| (t, must_change)))
}

pub async fn change_password(
    pool: &PgPool,
    user_id: Uuid,
    current: &str,
    next: &str,
    keep_token: &str,
) -> Result<(), AppError> {
    if current.len() > MAX_PASSWORD_BYTES || next.len() > MAX_PASSWORD_BYTES {
        return Err(AppError::Invalid("password too long".into()));
    }
    // Guessing `current` with a stolen cookie is limited like login is (5 wrong per 15 minutes per user).
    let key = format!("pw:{user_id}");
    if !claim_attempt(pool, &key, MAX_FAILURES).await? {
        return Err(AppError::TooManyAttempts);
    }
    // Argon2 (and its queue) runs before the transaction, so no pool connection or row lock waits on it.
    let (hash,): (String,) = sqlx::query_as("SELECT password_hash FROM users WHERE id = $1").bind(user_id).fetch_one(pool).await?;
    if !verify_blocking(current.to_string(), hash.clone()).await {
        return Err(AppError::WrongCurrent);
    }
    sqlx::query("DELETE FROM login_failures WHERE email = $1").bind(&key).execute(pool).await?; // stays reset even if the new password is rejected below
    if next.chars().count() < MIN_PASSWORD_CHARS {
        return Err(AppError::PasswordTooShort);
    }
    if next == current {
        return Err(AppError::SameAsOld);
    }
    let new_hash = hash_blocking(next.to_string()).await;
    // The row lock serialises this with an HR reset: whichever commits second sees the other's hash and sessions.
    let mut tx = pool.begin().await?;
    let (locked_hash,): (String,) = sqlx::query_as("SELECT password_hash FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
    let alive: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM sessions WHERE user_id = $1 AND token_hash = $2 AND expires_at > now())")
        .bind(user_id)
        .bind(hash_token(keep_token))
        .fetch_one(&mut *tx)
        .await?;
    if !alive {
        return Err(AppError::Unauthenticated); // revoked (e.g. by an HR reset) after this request was authenticated
    }
    if locked_hash != hash {
        return Err(AppError::WrongCurrent); // changed while we were hashing: `current` was checked against a stale hash
    }
    sqlx::query("UPDATE users SET password_hash = $2, must_change_password = false WHERE id = $1")
        .bind(user_id)
        .bind(new_hash)
        .execute(&mut *tx)
        .await?;
    revoke_all_sessions(&mut *tx, user_id, Some(keep_token)).await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test(migrations = "./migrations")]
    async fn concurrent_claims_allow_exactly_five(pool: PgPool) {
        let tasks: Vec<_> = (0..10)
            .map(|_| {
                let pool = pool.clone();
                tokio::spawn(async move { claim_attempt(&pool, "fresh@x.com", MAX_FAILURES).await.unwrap() })
            })
            .collect();
        let mut allowed = 0;
        for t in tasks {
            allowed += t.await.unwrap() as usize;
        }
        assert_eq!(allowed, 5);
    }

    /// The Argon2 gate is process-wide: only one test may drain it at a time.
    static GATE_TESTS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    /// The attempt counter exists once `change_password` is under way; the pause covers the one query before the queue.
    async fn wait_until_queued(pool: &PgPool, id: Uuid) {
        let sql = "SELECT EXISTS (SELECT 1 FROM login_failures WHERE email = $1)";
        while !sqlx::query_scalar::<_, bool>(sql).bind(format!("pw:{id}")).fetch_one(pool).await.unwrap() {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn change_password_does_not_overwrite_a_hash_changed_while_it_was_queued(pool: PgPool) {
        let (id,): (Uuid,) = sqlx::query_as("INSERT INTO users (email, name, password_hash, role) VALUES ('a@x.com', 'a', $1, 'employee') RETURNING id")
            .bind(hash_password("current-password-1"))
            .fetch_one(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO sessions (user_id, token_hash, expires_at) VALUES ($1, $2, now() + interval '1 hour')")
            .bind(id)
            .bind(hash_token("t"))
            .execute(&pool)
            .await
            .unwrap();
        let _gate = GATE_TESTS.lock().await;
        let mut permits = Vec::new();
        while let Ok(p) = password::gate().try_acquire() {
            permits.push(p);
        }
        let p = pool.clone();
        let task = tokio::spawn(async move { change_password(&p, id, "current-password-1", "a-brand-new-password", "t").await });
        wait_until_queued(&pool, id).await;
        // An HR reset commits the new hash before it revokes the sessions.
        sqlx::query("UPDATE users SET password_hash = 'reset-by-hr' WHERE id = $1").bind(id).execute(&pool).await.unwrap();
        drop(permits);
        let r = task.await.unwrap();
        assert!(matches!(r, Err(AppError::WrongCurrent)), "{r:?}");
        let hash: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1").bind(id).fetch_one(&pool).await.unwrap();
        assert_eq!(hash, "reset-by-hr");
        // The counter is cleared only after `current` verified, so this proves the old hash was read and the later check refused.
        let counters: i64 = sqlx::query_scalar("SELECT count(*) FROM login_failures").fetch_one(&pool).await.unwrap();
        assert_eq!(counters, 0);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn change_password_holds_no_row_lock_while_argon2_is_queued(pool: PgPool) {
        let (id,): (Uuid,) = sqlx::query_as("INSERT INTO users (email, name, password_hash, role) VALUES ('a@x.com', 'a', $1, 'employee') RETURNING id")
            .bind(hash_password("current-password-1"))
            .fetch_one(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO sessions (user_id, token_hash, expires_at) VALUES ($1, $2, now() + interval '1 hour')")
            .bind(id)
            .bind(hash_token("t"))
            .execute(&pool)
            .await
            .unwrap();
        let _gate = GATE_TESTS.lock().await;
        let mut permits = Vec::new();
        while let Ok(p) = password::gate().try_acquire() {
            permits.push(p);
        }
        let p = pool.clone();
        let task = tokio::spawn(async move { change_password(&p, id, "current-password-1", "a-brand-new-password", "t").await });
        wait_until_queued(&pool, id).await;
        let lock = sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR UPDATE NOWAIT").bind(id).execute(&pool).await;
        drop(permits);
        task.await.unwrap().unwrap();
        assert!(lock.is_ok(), "user row was locked while waiting for Argon2: {lock:?}");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn hr_create_and_reset_hold_no_lock_while_argon2_is_queued(pool: PgPool) {
        let (id,): (Uuid,) = sqlx::query_as("INSERT INTO users (email, name, password_hash, role) VALUES ('a@x.com', 'a', 'x', 'employee') RETURNING id")
            .fetch_one(&pool)
            .await
            .unwrap();
        let _gate = GATE_TESTS.lock().await;
        let mut permits = Vec::new();
        while let Ok(p) = password::gate().try_acquire() {
            permits.push(p);
        }
        let p = pool.clone();
        // Renaming and resetting in one request: the row update must not be locked while the hash is queued.
        let task = tokio::spawn(async move {
            let patch = crate::directory::UserPatch { name: Some("b".into()), ..Default::default() };
            crate::directory::patch_user(&p, id, id, patch, None, true).await.map(|_| ())
        });
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        let lock = sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR UPDATE NOWAIT").bind(id).execute(&pool).await;
        drop(permits);
        task.await.unwrap().unwrap();
        assert!(lock.is_ok(), "user row was locked while waiting for Argon2: {lock:?}");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn purge_removes_expired_sessions_only(pool: PgPool) {
        sqlx::query(
            "WITH u AS (INSERT INTO users (email, name, password_hash, role) VALUES ('a@x.com', 'a', 'x', 'employee') RETURNING id) \
             INSERT INTO sessions (user_id, token_hash, expires_at) \
             SELECT id, t, now() + d::interval FROM u, (VALUES ('old', '-1 hour'), ('live', '1 hour')) AS s(t, d)",
        )
        .execute(&pool)
        .await
        .unwrap();
        purge_expired_sessions(&pool).await.unwrap();
        let left: Vec<String> = sqlx::query_scalar("SELECT token_hash FROM sessions").fetch_all(&pool).await.unwrap();
        assert_eq!(left, ["live"]);
    }
}
