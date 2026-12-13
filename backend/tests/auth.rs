mod common;
use axum::{body::{to_bytes, Body}, http::{header, Method}, routing::get, Router};
use common::*;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use worklog_backend::{app, auth::CurrentUser};

async fn send(app: &Router, r: axum::http::Request<Body>) -> (u16, Value) {
    let res = app.clone().oneshot(r).await.unwrap();
    let st = res.status().as_u16();
    let b = to_bytes(res.into_body(), 1 << 20).await.unwrap();
    (st, serde_json::from_slice(&b).unwrap_or(Value::Null))
}
fn json_post(path: &str, cookie: Option<&str>, body: Value) -> axum::http::Request<Body> {
    let mut b = req(Method::POST, path).header(header::CONTENT_TYPE, "application/json");
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    b.body(Body::from(body.to_string())).unwrap()
}
fn get_as(path: &str, cookie: &str) -> axum::http::Request<Body> {
    req(Method::GET, path).header(header::COOKIE, cookie).body(Body::empty()).unwrap()
}
async fn login_status(app: &Router, email: &str, pw: &str) -> (u16, Value) {
    send(app, json_post("/api/auth/login", None, json!({ "email": email, "password": pw }))).await
}

#[sqlx::test(migrations = "./migrations")]
async fn login_sets_cookie_and_me_returns_user(pool: PgPool) {
    let (id, pw) = seed_user(&pool, "a@x.com", "employee", None).await;
    let app = test_app(pool);
    let res = app.clone().oneshot(json_post("/api/auth/login", None, json!({"email":"a@x.com","password":pw}))).await.unwrap();
    assert_eq!(res.status(), 200);
    let sc = res.headers().get(header::SET_COOKIE).unwrap().to_str().unwrap().to_string();
    assert!(sc.starts_with("wl_session=") && sc.contains("HttpOnly") && sc.contains("SameSite=Lax"), "{sc}");
    let cookie = login_cookie(&app, "a@x.com", &pw).await;
    let (st, me) = send(&app, get_as("/api/me", &cookie)).await;
    assert_eq!(st, 200);
    assert_eq!(me["id"], id.to_string());
    assert_eq!(me["role"], "employee");
    assert_eq!(me["isManager"], false);
    assert_eq!(me["pendingReviewCount"], 0);
    assert_eq!(me["mustChangePassword"], false);
    let (st, _) = send(&app, req(Method::GET, "/api/me").body(Body::empty()).unwrap()).await;
    assert_eq!(st, 401);
}

#[sqlx::test(migrations = "./migrations")]
async fn wrong_password_and_unknown_email_get_same_error(pool: PgPool) {
    seed_user(&pool, "a@x.com", "employee", None).await;
    let app = test_app(pool);
    let a = login_status(&app, "a@x.com", "wrong-password-1").await;
    let b = login_status(&app, "nobody@x.com", "wrong-password-1").await;
    assert_eq!(a.0, 422);
    assert_eq!(a, b);
    assert_eq!(a.1["error"], "INVALID");
}

#[sqlx::test(migrations = "./migrations")]
async fn email_is_case_insensitive(pool: PgPool) {
    let (_, pw) = seed_user(&pool, "a@x.com", "employee", None).await;
    let app = test_app(pool);
    assert_eq!(login_status(&app, "A@X.com", &pw).await.0, 200);
}

#[sqlx::test(migrations = "./migrations")]
async fn inactive_user_cannot_login(pool: PgPool) {
    let (id, pw) = seed_user(&pool, "a@x.com", "employee", None).await;
    sqlx::query("UPDATE users SET active=false WHERE id=$1").bind(id).execute(&pool).await.unwrap();
    let app = test_app(pool);
    let r = login_status(&app, "a@x.com", &pw).await;
    assert_eq!((r.0, r.1["error"].as_str()), (422, Some("INVALID")));
}

#[sqlx::test(migrations = "./migrations")]
async fn five_failures_lock_for_fifteen_minutes(pool: PgPool) {
    let (_, pw) = seed_user(&pool, "a@x.com", "employee", None).await;
    let app = test_app(pool.clone());
    for _ in 0..5 {
        assert_eq!(login_status(&app, "a@x.com", "wrong-password-1").await.0, 422);
    }
    let r = login_status(&app, "a@x.com", &pw).await;
    assert_eq!((r.0, r.1["error"].as_str()), (422, Some("INVALID")));
    let (mins,): (f64,) = sqlx::query_as("SELECT (extract(epoch FROM locked_until - now())/60)::float8 FROM login_failures")
        .fetch_one(&pool).await.unwrap();
    assert!((14.0..=15.0).contains(&mins), "{mins}");
    sqlx::query("UPDATE login_failures SET locked_until = now() - interval '1 minute'").execute(&pool).await.unwrap();
    assert_eq!(login_status(&app, "a@x.com", &pw).await.0, 200);
}

#[sqlx::test(migrations = "./migrations")]
async fn expired_session_is_unauthenticated(pool: PgPool) {
    let (_, pw) = seed_user(&pool, "a@x.com", "employee", None).await;
    let app = test_app(pool.clone());
    let cookie = login_cookie(&app, "a@x.com", &pw).await;
    sqlx::query("UPDATE sessions SET expires_at = now() - interval '1 second'").execute(&pool).await.unwrap();
    assert_eq!(send(&app, get_as("/api/me", &cookie)).await.0, 401);
}

#[sqlx::test(migrations = "./migrations")]
async fn deactivated_user_session_stops_working(pool: PgPool) {
    let (id, pw) = seed_user(&pool, "a@x.com", "employee", None).await;
    let app = test_app(pool.clone());
    let cookie = login_cookie(&app, "a@x.com", &pw).await;
    assert_eq!(send(&app, get_as("/api/me", &cookie)).await.0, 200);
    sqlx::query("UPDATE users SET active=false WHERE id=$1").bind(id).execute(&pool).await.unwrap();
    assert_eq!(send(&app, get_as("/api/me", &cookie)).await.0, 401);
}

#[sqlx::test(migrations = "./migrations")]
async fn must_change_password_blocks_other_routes(pool: PgPool) {
    let (id, pw) = seed_user(&pool, "a@x.com", "employee", None).await;
    sqlx::query("UPDATE users SET must_change_password=true WHERE id=$1").bind(id).execute(&pool).await.unwrap();
    let state = test_state(pool);
    let probe = Router::new()
        .route("/api/_probe", get(|_u: CurrentUser| async { "ok" }))
        .with_state(state.clone());
    let app = app(state).merge(probe);
    let cookie = login_cookie(&app, "a@x.com", &pw).await;
    let (st, body) = send(&app, get_as("/api/_probe", &cookie)).await;
    assert_eq!((st, body["error"].as_str()), (403, Some("MUST_CHANGE_PASSWORD")));
    let (st, me) = send(&app, get_as("/api/me", &cookie)).await;
    assert_eq!((st, me["mustChangePassword"].clone()), (200, json!(true)));
}

#[sqlx::test(migrations = "./migrations")]
async fn change_password_rules_and_revokes_other_sessions(pool: PgPool) {
    let (id, pw) = seed_user(&pool, "a@x.com", "employee", None).await;
    sqlx::query("UPDATE users SET must_change_password=true WHERE id=$1").bind(id).execute(&pool).await.unwrap();
    let app = test_app(pool);
    let c1 = login_cookie(&app, "a@x.com", &pw).await;
    let c2 = login_cookie(&app, "a@x.com", &pw).await;
    let change = |cur: &str, next: &str| json_post("/api/me/password", Some(&c1), json!({"current":cur,"next":next}));
    let err = |r: (u16, Value)| (r.0, r.1["error"].as_str().unwrap().to_string());
    assert_eq!(err(send(&app, change(&pw, "short")).await), (422, "PASSWORD_TOO_SHORT".into()));
    assert_eq!(err(send(&app, change(&pw, &pw)).await), (422, "SAME_AS_OLD".into()));
    assert_eq!(err(send(&app, change("not-the-password", "a-brand-new-password")).await), (422, "WRONG_CURRENT".into()));
    assert_eq!(send(&app, change(&pw, "a-brand-new-password")).await.0, 204);
    assert_eq!(send(&app, get_as("/api/me", &c2)).await.0, 401);
    let (st, me) = send(&app, get_as("/api/me", &c1)).await;
    assert_eq!((st, me["mustChangePassword"].clone()), (200, json!(false)));
    login_cookie(&app, "a@x.com", "a-brand-new-password").await;
}

#[sqlx::test(migrations = "./migrations")]
async fn mutating_request_without_or_with_wrong_origin_is_403(pool: PgPool) {
    let (_, pw) = seed_user(&pool, "a@x.com", "employee", None).await;
    let app = test_app(pool);
    let body = json!({"email":"a@x.com","password":pw}).to_string();
    for origin in [None, Some("http://evil.example")] {
        let mut b = axum::http::Request::builder().method(Method::POST).uri("/api/auth/login").header(header::CONTENT_TYPE, "application/json");
        if let Some(o) = origin {
            b = b.header(header::ORIGIN, o);
        }
        let (st, v) = send(&app, b.body(Body::from(body.clone())).unwrap()).await;
        assert_eq!((st, v["error"].as_str()), (403, Some("BAD_ORIGIN")));
    }
    // GET needs no Origin
    let (st, _) = send(&app, axum::http::Request::get("/api/health").body(Body::empty()).unwrap()).await;
    assert_eq!(st, 200);
}

#[sqlx::test(migrations = "./migrations")]
async fn failures_outside_window_do_not_lock(pool: PgPool) {
    let (_, pw) = seed_user(&pool, "a@x.com", "employee", None).await;
    let app = test_app(pool.clone());
    for _ in 0..4 {
        assert_eq!(login_status(&app, "a@x.com", "wrong-password-1").await.0, 422);
    }
    sqlx::query("UPDATE login_failures SET window_started_at = now() - interval '16 minutes'").execute(&pool).await.unwrap();
    assert_eq!(login_status(&app, "a@x.com", "wrong-password-1").await.0, 422);
    assert_eq!(login_status(&app, "a@x.com", &pw).await.0, 200);
}

#[sqlx::test(migrations = "./migrations")]
async fn concurrent_failures_cannot_exceed_limit(pool: PgPool) {
    let (_, pw) = seed_user(&pool, "a@x.com", "employee", None).await;
    let app = test_app(pool.clone());
    let tasks: Vec<_> = (0..10)
        .map(|_| {
            let app = app.clone();
            tokio::spawn(async move { login_status(&app, "a@x.com", "wrong-password-1").await.0 })
        })
        .collect();
    for t in tasks {
        assert_eq!(t.await.unwrap(), 422);
    }
    let (count, locked): (i32, bool) = sqlx::query_as("SELECT count, locked_until > now() FROM login_failures")
        .fetch_one(&pool).await.unwrap();
    assert_eq!((count, locked), (5, true), "only 5 attempts may be counted/verified");
    assert_eq!(login_status(&app, "a@x.com", &pw).await.0, 422);
}
