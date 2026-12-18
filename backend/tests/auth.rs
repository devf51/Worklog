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
    assert_eq!(me["hasManager"], false);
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
    let (mins,): (f64,) = sqlx::query_as("SELECT (extract(epoch FROM locked_until - now())/60)::float8 FROM login_failures WHERE email = 'a@x.com|unknown'")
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
    let (locked,): (bool,) = sqlx::query_as("SELECT locked_until > now() FROM login_failures WHERE email = 'a@x.com|unknown'")
        .fetch_one(&pool).await.unwrap();
    assert!(locked);
    assert_eq!(login_status(&app, "a@x.com", &pw).await.0, 422);
}

async fn failure_rows(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM login_failures").fetch_one(pool).await.unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn change_password_needs_the_callers_session_to_still_exist(pool: PgPool) {
    // HR reset revokes sessions; a change_password that already passed the extractor must not overwrite the reset.
    let (id, pw) = seed_user(&pool, "a@x.com", "employee", None).await;
    let r = worklog_backend::auth::change_password(&pool, id, &pw, "a-brand-new-password", "no-such-session-token").await;
    assert!(matches!(r, Err(worklog_backend::error::AppError::Unauthenticated)), "{r:?}");
    let (hash,): (String,) = sqlx::query_as("SELECT password_hash FROM users WHERE id=$1").bind(id).fetch_one(&pool).await.unwrap();
    assert!(worklog_backend::auth::password::verify_password(&pw, &hash), "password must be unchanged");
}

#[sqlx::test(migrations = "./migrations")]
async fn session_is_only_created_for_the_hash_that_was_verified(pool: PgPool) {
    use worklog_backend::auth::session::create_session_for_hash;
    let (id, _) = seed_user(&pool, "a@x.com", "employee", None).await;
    let (hash,): (String,) = sqlx::query_as("SELECT password_hash FROM users WHERE id=$1").bind(id).fetch_one(&pool).await.unwrap();
    assert!(create_session_for_hash(&pool, id, &hash).await.unwrap().is_some());
    sqlx::query("UPDATE users SET password_hash='changed' WHERE id=$1").bind(id).execute(&pool).await.unwrap();
    assert!(create_session_for_hash(&pool, id, &hash).await.unwrap().is_none(), "stale hash must not get a session");
}

#[sqlx::test(migrations = "./migrations")]
async fn oversized_password_or_email_is_refused_without_hashing_or_a_failure_row(pool: PgPool) {
    seed_user(&pool, "a@x.com", "employee", None).await;
    let app = test_app(pool.clone());
    let (st, _) = login_status(&app, "a@x.com", &"x".repeat(2000)).await;
    assert_eq!(st, 422);
    let (st, _) = login_status(&app, &format!("{}@x.com", "a".repeat(300)), "whatever-password").await;
    assert_eq!(st, 422);
    assert_eq!(failure_rows(&pool).await, 0, "refused before counting");
}

#[sqlx::test(migrations = "./migrations")]
async fn unknown_emails_do_not_grow_login_failures(pool: PgPool) {
    seed_user(&pool, "a@x.com", "employee", None).await;
    let app = test_app(pool.clone());
    for i in 0..5 {
        assert_eq!(login_status(&app, &format!("nobody{i}@x.com"), "wrong-password-1").await.0, 422);
    }
    assert_eq!(failure_rows(&pool).await, 0);
    assert_eq!(login_status(&app, "a@x.com", "wrong-password-1").await.0, 422);
    assert_eq!(failure_rows(&pool).await, 2, "one counter per address and one per account");
}

#[sqlx::test(migrations = "./migrations")]
async fn change_password_guesses_are_limited_and_oversized_input_refused(pool: PgPool) {
    let (_, pw) = seed_user(&pool, "a@x.com", "employee", None).await;
    let app = test_app(pool);
    let c = login_cookie(&app, "a@x.com", &pw).await;
    let change = |cur: &str| json_post("/api/me/password", Some(&c), json!({"current":cur,"next":"a-brand-new-password"}));
    let (st, e) = send(&app, change(&"x".repeat(2000))).await;
    assert_eq!((st, e["error"].as_str()), (422, Some("INVALID")));
    for _ in 0..5 {
        assert_eq!(send(&app, change("wrong-current-pass")).await.1["error"], "WRONG_CURRENT");
    }
    let (st, e) = send(&app, change(&pw)).await; // even the right password is refused once the guesses ran out
    assert_eq!((st, e["error"].as_str()), (429, Some("TOO_MANY_ATTEMPTS")));
}

#[sqlx::test(migrations = "./migrations")]
async fn hr_reset_clears_a_login_lock(pool: PgPool) {
    let (hr, hrpw) = seed_user(&pool, "hr@x.com", "hr", None).await;
    let (user, _) = seed_user(&pool, "a@x.com", "employee", None).await;
    let _ = hr;
    let app = test_app(pool.clone());
    for _ in 0..5 {
        login_status(&app, "a@x.com", "wrong-password-1").await;
    }
    let locked: bool = sqlx::query_scalar("SELECT locked_until > now() FROM login_failures WHERE email = 'a@x.com|unknown'").fetch_one(&pool).await.unwrap();
    assert!(locked);
    let c = login_cookie(&app, "hr@x.com", &hrpw).await;
    let r = req(Method::PATCH, &format!("/api/hr/users/{user}")).header(header::COOKIE, &c).header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "resetPassword": true }).to_string())).unwrap();
    let (st, v) = send(&app, r).await;
    assert_eq!(st, 200);
    let temp = v["tempPassword"].as_str().expect("temp password").to_string();
    login_cookie(&app, "a@x.com", &temp).await;
}

fn login_from(ip: &str, email: &str, pw: &str) -> axum::http::Request<Body> {
    req(Method::POST, "/api/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-forwarded-for", ip)
        .body(Body::from(json!({ "email": email, "password": pw }).to_string()))
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn a_guesser_on_one_ip_cannot_lock_the_owner_out(pool: PgPool) {
    let (_, pw) = seed_user(&pool, "a@x.com", "employee", None).await;
    let app = test_app(pool);
    for _ in 0..8 {
        assert_eq!(send(&app, login_from("203.0.113.9", "a@x.com", "wrong-password-1")).await.0, 422);
    }
    // the attacker's address is locked even for the right password...
    assert_eq!(send(&app, login_from("203.0.113.9", "a@x.com", &pw)).await.0, 422);
    // ...but the owner, from elsewhere, still gets in
    assert_eq!(send(&app, login_from("198.51.100.7", "a@x.com", &pw)).await.0, 200);
}

#[sqlx::test(migrations = "./migrations")]
async fn guessing_from_many_addresses_hits_the_account_wide_ceiling(pool: PgPool) {
    let (_, pw) = seed_user(&pool, "a@x.com", "employee", None).await;
    let app = test_app(pool);
    for i in 0..50 {
        assert_eq!(send(&app, login_from(&format!("10.0.0.{i}"), "a@x.com", "wrong-password-1")).await.0, 422);
    }
    assert_eq!(send(&app, login_from("198.51.100.7", "a@x.com", &pw)).await.0, 422, "account-wide lock after 50 failures");
}

#[sqlx::test(migrations = "./migrations")]
async fn stale_failure_rows_are_purged_but_live_ones_stay(pool: PgPool) {
    sqlx::query("INSERT INTO login_failures (email, count, window_started_at, locked_until) VALUES \
        ('old|1.1.1.1', 2, now() - interval '2 hours', NULL), \
        ('expired|1.1.1.1', 5, now() - interval '2 hours', now() - interval '1 hour'), \
        ('fresh|1.1.1.1', 2, now(), NULL), \
        ('locked|1.1.1.1', 5, now() - interval '1 minute', now() + interval '10 minutes')")
        .execute(&pool).await.unwrap();
    worklog_backend::auth::purge_stale_failures(&pool).await.unwrap();
    let mut left: Vec<String> = sqlx::query_scalar("SELECT email FROM login_failures").fetch_all(&pool).await.unwrap();
    left.sort();
    assert_eq!(left, vec!["fresh|1.1.1.1", "locked|1.1.1.1"]);
}
