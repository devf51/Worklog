use std::{env, net::SocketAddr};

#[derive(Clone)] // no Debug: database_url may hold a password
pub struct Config {
    pub database_url: String,
    /// Owner connection for migrations when `database_url` is the restricted app role (deploy/app_role.sql).
    pub migration_database_url: Option<String>,
    pub bind_addr: SocketAddr,
    pub app_origin: String,
    pub cookie_secure: bool,
    /// Behind a reverse proxy: take the client address from the last `X-Forwarded-For` entry (the one the proxy appended).
    pub trust_proxy: bool,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let database_url = env::var("DATABASE_URL").map_err(|_| "DATABASE_URL is required")?;
        let migration_database_url = env::var("MIGRATION_DATABASE_URL").ok();
        let bind_addr = env::var("BIND_ADDR")
            .unwrap_or_else(|_| "127.0.0.1:8080".into())
            .parse()
            .map_err(|e| format!("BIND_ADDR: {e}"))?;
        let app_origin = env::var("APP_ORIGIN").map_err(|_| "APP_ORIGIN is required")?;
        let cookie_secure = env::var("COOKIE_SECURE").is_ok_and(|v| v == "true" || v == "1");
        let trust_proxy = env::var("TRUST_PROXY").is_ok_and(|v| v == "true" || v == "1");
        Ok(Self { database_url, migration_database_url, bind_addr, app_origin, cookie_secure, trust_proxy })
    }
}
