mod common;

use axum::{body::{to_bytes, Body}, http::{header, Method}, Router};
use common::*;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;
use worklog_backend::{directory, error::AppError, model::{Actor, Role}, reports};

async fn post_json(app: &Router, path: &str, cookie: Option<&str>, body: Value) -> (u16, Value) {
    let mut b = req(Method::POST, path).header(header::CONTENT_TYPE, "application/json");
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    let res = app.clone().oneshot(b.body(Body::from(body.to_string())).unwrap()).await.unwrap();
    let st = res.status().as_u16();
    let bytes = to_bytes(res.into_body(), 1 << 20).await.unwrap();
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

fn employee(id: Uuid) -> Actor {
    Actor { id, role: Role::Employee, active: true }
}

#[sqlx::test(migrations = "./migrations")]
async fn a_file_name_over_255_characters_is_refused(pool: PgPool) {
    let (id, _) = seed_user(&pool, "a@x.com", "employee", None).await;
    let ok = format!("{}.pdf", "ก".repeat(251));
    let (report, _) = reports::upload(&pool, &employee(id), &ok, b"%PDF").await.unwrap();
    let long = format!("{}.pdf", "ก".repeat(252));
    let r = reports::upload(&pool, &employee(id), &long, b"%PDF").await;
    assert!(matches!(r, Err(AppError::NameTooLong)), "{r:?}");
    let r = reports::add_version(&pool, &employee(id), report, &long, b"%PDF").await;
    assert!(matches!(r, Err(AppError::NameTooLong)), "{r:?}");
}

#[sqlx::test(migrations = "./migrations")]
async fn over_long_hr_input_is_refused(pool: PgPool) {
    let (hr, pw) = seed_user(&pool, "hr@x.com", "hr", None).await;
    let app = test_app(pool.clone());
    let c = login_cookie(&app, "hr@x.com", &pw).await;
    let long = "n".repeat(201);
    let (st, _) = post_json(&app, "/api/hr/users", Some(&c), json!({"email":"b@x.com","name":long,"role":"employee"})).await;
    assert_eq!(st, 422);
    let email = format!("{}@x.com", "e".repeat(250));
    let (st, _) = post_json(&app, "/api/hr/users", Some(&c), json!({"email":email,"name":"b","role":"employee"})).await;
    assert_eq!(st, 422);
    assert!(matches!(directory::create_department(&pool, hr, &long).await, Err(AppError::Invalid(_))));
}

#[sqlx::test(migrations = "./migrations")]
async fn only_uploads_may_send_a_large_body(pool: PgPool) {
    let app = test_app(pool);
    let (st, _) = post_json(&app, "/api/auth/login", None, json!({"email":"a@x.com","password":"p".repeat(100_000)})).await;
    assert_eq!(st, 413);
}

#[sqlx::test(migrations = "./migrations")]
async fn evidence_and_audit_tables_cannot_be_truncated(pool: PgPool) {
    for sql in ["TRUNCATE audit_log", "TRUNCATE report_versions", "TRUNCATE users CASCADE"] {
        let r = sqlx::query(sql).execute(&pool).await;
        assert!(r.is_err(), "{sql} was allowed");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn every_foreign_key_has_an_index(pool: PgPool) {
    let missing: Vec<String> = sqlx::query_scalar(
        "SELECT c.conrelid::regclass::text || '.' || a.attname FROM pg_constraint c \
         JOIN pg_attribute a ON a.attrelid = c.conrelid AND a.attnum = c.conkey[1] \
         WHERE c.contype = 'f' AND NOT EXISTS (SELECT 1 FROM pg_index i \
           WHERE i.indrelid = c.conrelid AND i.indkey[0] = c.conkey[1] AND i.indpred IS NULL)",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(missing.is_empty(), "{missing:?}");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_report_cannot_have_two_pending_versions(pool: PgPool) {
    let (id, _) = seed_user(&pool, "a@x.com", "employee", None).await;
    let (report, _) = reports::upload(&pool, &employee(id), "a.pdf", b"%PDF").await.unwrap();
    let r = sqlx::query(
        "INSERT INTO report_versions (report_id, version_no, file_name, file_bytes, sha256, status) VALUES ($1, 2, 'b', 'x', 'x', 'pending')",
    )
    .bind(report)
    .execute(&pool)
    .await;
    assert!(r.is_err());
}

#[sqlx::test(migrations = "./migrations")]
async fn a_password_reset_that_cannot_end_the_sessions_changes_nothing(pool: PgPool) {
    let (hr, _) = seed_user(&pool, "hr@x.com", "hr", None).await;
    let (id, pw) = seed_user(&pool, "a@x.com", "employee", None).await;
    login_cookie(&test_app(pool.clone()), "a@x.com", &pw).await;
    sqlx::query("CREATE TRIGGER fail_delete BEFORE DELETE ON sessions FOR EACH ROW EXECUTE FUNCTION forbid_change()")
        .execute(&pool)
        .await
        .unwrap();
    let before: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1").bind(id).fetch_one(&pool).await.unwrap();
    assert!(directory::reset_password(&pool, hr, id).await.is_err());
    let after: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1").bind(id).fetch_one(&pool).await.unwrap();
    assert_eq!(before, after);
}

#[sqlx::test(migrations = "./migrations")]
async fn app_connections_have_a_statement_timeout(pool: PgPool) {
    let app_pool = PgPool::connect_with(worklog_backend::app_connect_options((*pool.connect_options()).clone())).await.unwrap();
    let t: String = sqlx::query_scalar("SHOW statement_timeout").fetch_one(&app_pool).await.unwrap();
    assert_eq!(t, "30s");
}
