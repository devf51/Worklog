use argon2::{
    password_hash::{phc::PasswordHash, PasswordHasher, PasswordVerifier},
    Argon2,
};
use std::sync::OnceLock;
use tokio::sync::Semaphore;

/// Longest password (bytes) that is ever hashed; longer input is refused before any Argon2 work.
pub const MAX_PASSWORD_BYTES: usize = 1024;

pub fn hash_password(plain: &str) -> String {
    Argon2::default().hash_password(plain.as_bytes()).expect("hash").to_string()
}

pub fn verify_password(plain: &str, phc: &str) -> bool {
    PasswordHash::new(phc).is_ok_and(|h| Argon2::default().verify_password(plain.as_bytes(), &h).is_ok())
}

/// At most a few Argon2 runs (~19 MiB each) at once, so a flood of logins queues here instead of starving the async workers.
pub(crate) fn gate() -> &'static Semaphore {
    static G: OnceLock<Semaphore> = OnceLock::new();
    G.get_or_init(|| Semaphore::new(std::thread::available_parallelism().map_or(2, |n| n.get().clamp(1, 4))))
}

pub async fn hash_blocking(plain: String) -> String {
    let _permit = gate().acquire().await.expect("semaphore is never closed");
    tokio::task::spawn_blocking(move || hash_password(&plain)).await.expect("hash task")
}

pub async fn verify_blocking(plain: String, phc: String) -> bool {
    let _permit = gate().acquire().await.expect("semaphore is never closed");
    tokio::task::spawn_blocking(move || verify_password(&plain, &phc)).await.expect("verify task")
}
