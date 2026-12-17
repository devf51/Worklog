use crate::error::AppError;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::Rng;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

pub const SESSION_HOURS: i64 = 12;

pub fn hash_token(token: &str) -> String {
    Sha256::digest(token.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// New session only if `phc` is still the user's current hash (row share-locked, so a concurrent password change
/// either commits first and this inserts nothing, or waits for this insert and then revokes it). None = no session.
pub async fn create_session_for_hash(pool: &PgPool, user_id: Uuid, phc: &str) -> Result<Option<String>, AppError> {
    let mut raw = [0u8; 32];
    rand::rng().fill_bytes(&mut raw);
    let token = URL_SAFE_NO_PAD.encode(raw);
    let n = sqlx::query(
        "INSERT INTO sessions (user_id, token_hash, expires_at) \
         SELECT id, $2, now() + make_interval(hours => $3) FROM users WHERE id = $1 AND password_hash = $4 AND active FOR SHARE",
    )
    .bind(user_id)
    .bind(hash_token(&token))
    .bind(SESSION_HOURS as i32)
    .bind(phc)
    .execute(pool)
    .await?
    .rows_affected();
    Ok((n == 1).then_some(token))
}

pub async fn revoke_all_sessions(db: impl sqlx::PgExecutor<'_>, user_id: Uuid, keep_token: Option<&str>) -> Result<(), AppError> {
    sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND ($2::text IS NULL OR token_hash <> $2)")
        .bind(user_id)
        .bind(keep_token.map(hash_token))
        .execute(db)
        .await?;
    Ok(())
}
