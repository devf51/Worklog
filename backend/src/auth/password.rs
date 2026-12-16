use argon2::{
    password_hash::{phc::PasswordHash, PasswordHasher, PasswordVerifier},
    Argon2,
};

pub fn hash_password(plain: &str) -> String {
    Argon2::default().hash_password(plain.as_bytes()).expect("hash").to_string()
}

pub fn verify_password(plain: &str, phc: &str) -> bool {
    PasswordHash::new(phc).is_ok_and(|h| Argon2::default().verify_password(plain.as_bytes(), &h).is_ok())
}
