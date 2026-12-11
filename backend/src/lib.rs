use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use argon2::Argon2;
use axum::extract::{DefaultBodyLimit, FromRequestParts, State};
use axum::http::{header, request::Parts, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

pub mod items;
pub mod portfolio;
pub mod review;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub upload_dir: String,
}

pub struct E(pub StatusCode, pub String);
pub type R<T> = Result<T, E>;
pub fn err<T>(c: StatusCode, m: &str) -> R<T> {
    Err(E(c, m.into()))
}
impl IntoResponse for E {
    fn into_response(self) -> Response {
        (self.0, Json(serde_json::json!({ "error": self.1 }))).into_response()
    }
}
impl From<sqlx::Error> for E {
    fn from(e: sqlx::Error) -> Self {
        eprintln!("db error: {e}");
        E(StatusCode::INTERNAL_SERVER_ERROR, "internal error".into())
    }
}

pub struct Me {
    pub id: Uuid,
    pub role: String,
}

fn sha(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}
fn cookie_sid(h: &HeaderMap) -> Option<String> {
    let c = h.get(header::COOKIE)?.to_str().ok()?;
    c.split(';').find_map(|p| p.trim().strip_prefix("sid=").map(String::from))
}

impl FromRequestParts<AppState> for Me {
    type Rejection = E;
    async fn from_request_parts(p: &mut Parts, st: &AppState) -> R<Me> {
        let Some(sid) = cookie_sid(&p.headers) else {
            return err(StatusCode::UNAUTHORIZED, "login required");
        };
        let row: Option<(Uuid, String)> = sqlx::query_as(
            "SELECT u.id, u.role FROM sessions s JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = $1 AND s.expires_at > now()",
        )
        .bind(sha(&sid))
        .fetch_optional(&st.db)
        .await?;
        match row {
            Some((id, role)) => Ok(Me { id, role }),
            None => err(StatusCode::UNAUTHORIZED, "login required"),
        }
    }
}

/// CSRF: cookie เป็น SameSite=Lax; ที่นี่ปฏิเสธ POST/PUT ที่ Origin ไม่ตรง Host
async fn check_origin(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    if req.method() != axum::http::Method::GET {
        let h = req.headers();
        if let Some(o) = h.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
            // เบื้องหลัง Next.js rewrite: Host ถูกเปลี่ยนเป็น backend แต่ x-forwarded-host คือ host เดิม
            // (ปลอดภัยเพราะ backend bind แค่ 127.0.0.1 — ห้ามเปิดสู่เน็ตตรงๆ)
            let host = h.get("x-forwarded-host").or(h.get(header::HOST)).and_then(|v| v.to_str().ok()).unwrap_or("");
            if o.split("://").nth(1) != Some(host) {
                return E(StatusCode::FORBIDDEN, "bad origin".into()).into_response();
            }
        }
    }
    next.run(req).await
}

pub fn hash_password(pw: &str) -> String {
    Argon2::default().hash_password(pw.as_bytes()).unwrap().to_string()
}

#[derive(Deserialize)]
struct Login {
    username: String,
    password: String,
}

async fn login(State(st): State<AppState>, Json(l): Json<Login>) -> R<Response> {
    let row: Option<(Uuid, String, String, String)> =
        sqlx::query_as("SELECT id, pw_hash, name, role FROM users WHERE username = $1")
            .bind(&l.username)
            .fetch_optional(&st.db)
            .await?;
    let bad = || err(StatusCode::UNAUTHORIZED, "bad credentials");
    let Some((id, pw_hash, name, role)) = row else { return bad() };
    let ok = PasswordHash::new(&pw_hash)
        .map(|h| Argon2::default().verify_password(l.password.as_bytes(), &h).is_ok())
        .unwrap_or(false);
    if !ok {
        return bad();
    }
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    sqlx::query("INSERT INTO sessions VALUES ($1, $2, now() + interval '7 days')")
        .bind(sha(&token))
        .bind(id)
        .execute(&st.db)
        .await?;
    let cookie = format!("sid={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age=604800");
    Ok(([(header::SET_COOKIE, cookie)], Json(serde_json::json!({ "id": id, "name": name, "role": role }))).into_response())
}

async fn logout(State(st): State<AppState>, h: HeaderMap) -> R<Response> {
    if let Some(sid) = cookie_sid(&h) {
        sqlx::query("DELETE FROM sessions WHERE token_hash = $1").bind(sha(&sid)).execute(&st.db).await?;
    }
    Ok(([(header::SET_COOKIE, "sid=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0")], StatusCode::NO_CONTENT).into_response())
}

async fn me(State(st): State<AppState>, me: Me) -> R<Json<serde_json::Value>> {
    let (name,): (String,) = sqlx::query_as("SELECT name FROM users WHERE id = $1").bind(me.id).fetch_one(&st.db).await?;
    let (reports,): (i64,) = sqlx::query_as("SELECT count(*) FROM users WHERE manager_id = $1").bind(me.id).fetch_one(&st.db).await?;
    Ok(Json(serde_json::json!({ "id": me.id, "name": name, "role": me.role, "is_manager": reports > 0 })))
}

pub fn app(st: AppState) -> Router {
    Router::new()
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/me", get(me))
        .route("/api/items", get(items::list_mine).post(items::create))
        .route("/api/items/{id}", axum::routing::put(items::update))
        .route("/api/review", get(review::queue))
        .route("/api/items/{id}/confirm", post(review::confirm))
        .route("/api/items/{id}/reject", post(review::reject))
        .route("/api/portfolio/{id}", get(portfolio::get))
        .route("/api/portfolio/{id}/summary", post(portfolio::add_summary))
        .route("/api/people", get(portfolio::people))
        .route("/api/file/{id}", get(items::download))
        .layer(axum::middleware::from_fn(check_origin))
        .layer(DefaultBodyLimit::max(20 * 1024 * 1024)) // shortcut: 20 MB ค่าที่ตั้งเอง ปรับได้
        .with_state(st)
}

pub async fn connect(url: &str) -> PgPool {
    let db = PgPool::connect(url).await.expect("connect db");
    sqlx::migrate!().run(&db).await.expect("migrate");
    db
}
