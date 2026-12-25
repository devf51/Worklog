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

#[sqlx::test(migrations = "./migrations")]
async fn a_real_sized_pdf_uploads_over_http(pool: PgPool) {
    let (_, pw) = seed_user(&pool, "a@x.com", "employee", None).await;
    let app = test_app(pool);
    let c = login_cookie(&app, "a@x.com", &pw).await;
    let mut body = b"--XB\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.pdf\"\r\n\r\n%PDF".to_vec();
    body.resize(body.len() + 1_000_000, b'a');
    body.extend_from_slice(b"\r\n--XB--\r\n");
    let r = req(Method::POST, "/api/reports").header(header::COOKIE, c).header(header::CONTENT_TYPE, "multipart/form-data; boundary=XB");
    assert_eq!(app.oneshot(r.body(Body::from(body)).unwrap()).await.unwrap().status(), 201);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_report_cannot_be_moved_or_deleted(pool: PgPool) {
    let (a, _) = seed_user(&pool, "a@x.com", "employee", None).await;
    let (b, _) = seed_user(&pool, "b@x.com", "employee", None).await;
    let (report, _) = reports::upload(&pool, &employee(a), "a.pdf", b"%PDF").await.unwrap();
    let r = sqlx::query("UPDATE reports SET owner_id = $2 WHERE id = $1").bind(report).bind(b).execute(&pool).await;
    assert!(r.is_err(), "evidence was moved to another person");
}

#[sqlx::test(migrations = "./migrations")]
async fn an_email_longer_than_login_accepts_is_refused_at_creation(pool: PgPool) {
    let (hr, _) = seed_user(&pool, "hr@x.com", "hr", None).await;
    let email = format!("{}@x.com", "ก".repeat(90)); // 96 characters, 276 bytes
    let u = directory::NewUser { email, name: "b".into(), role: Role::Employee, department_id: None, manager_id: None };
    assert!(matches!(directory::create_user(&pool, hr, u).await, Err(AppError::Invalid(_))));
}

/// Runs deploy/app_role.sql for real, then uses the app as `worklog_app`. The role is cluster-wide, so it is
/// removed afterwards only if this test created it.
#[sqlx::test(migrations = "./migrations")]
async fn the_app_works_as_the_restricted_role_and_cannot_destroy_history(pool: PgPool) {
    let owner = pool.connect_options();
    let db = owner.get_database().unwrap().to_string();
    let existed: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'worklog_app')").fetch_one(&pool).await.unwrap();
    let psql = std::process::Command::new("psql")
        .args(["-X", "-q", "-h", owner.get_host(), "-p", &owner.get_port().to_string(), "-U", owner.get_username(), "-d", &db])
        .args(["-f", "deploy/app_role.sql"])
        .output()
        .expect("psql");
    assert!(psql.status.success(), "{}", String::from_utf8_lossy(&psql.stderr));
    let app = PgPool::connect_with((*owner).clone().username("worklog_app")).await.unwrap();

    worklog_backend::prepare_schema(&app, false).await.expect("can tell the schema is current");
    let (boss, _) = seed_user(&pool, "boss@x.com", "employee", None).await;
    let (a, pw) = seed_user(&pool, "a@x.com", "employee", Some(boss)).await;
    login_cookie(&test_app(app.clone()), "a@x.com", &pw).await;
    let (report, _) = reports::upload(&app, &employee(a), "a.pdf", b"%PDF").await.unwrap();
    let v2 = reports::add_version(&app, &employee(a), report, "a.pdf", b"%PDF").await.unwrap();
    reports::confirm(&app, &employee(boss), v2).await.unwrap();
    directory::reset_password(&app, boss, a).await.unwrap();

    for sql in [
        "TRUNCATE audit_log",
        "DELETE FROM audit_log",
        "UPDATE audit_log SET action = 'x'",
        "DELETE FROM report_versions",
        "DELETE FROM reports",
        "DELETE FROM users",
        "ALTER TABLE report_versions DISABLE TRIGGER ALL",
    ] {
        let e = sqlx::query(sql).execute(&app).await.expect_err(sql);
        assert_eq!(e.as_database_error().and_then(|d| d.code()).as_deref(), Some("42501"), "{sql}: {e}");
    }
    app.close().await;
    sqlx::raw_sql("DROP OWNED BY worklog_app").execute(&pool).await.unwrap(); // this database only
    if !existed {
        sqlx::raw_sql("DROP ROLE worklog_app").execute(&pool).await.unwrap();
    }
}

async fn get_json(app: &Router, path: &str, cookie: &str) -> Vec<Value> {
    let r = req(Method::GET, path).header(header::COOKIE, cookie).body(Body::empty()).unwrap();
    let res = app.clone().oneshot(r).await.unwrap();
    assert_eq!(res.status(), 200, "{path}");
    serde_json::from_slice(&to_bytes(res.into_body(), 1 << 22).await.unwrap()).unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn long_lists_come_in_pages_of_100_without_gaps(pool: PgPool) {
    let (boss, pw) = seed_user(&pool, "boss@x.com", "hr", None).await;
    // 205 reports of the boss; equal names and equal upload times, so only the tie-break keeps the pages apart.
    sqlx::query(
        "WITH u AS (INSERT INTO users (email, name, password_hash, role, manager_id) \
                    SELECT 'u' || g || '@x', 'same', 'x', 'employee', $1 FROM generate_series(1, 205) g RETURNING id), \
              r AS (INSERT INTO reports (owner_id) SELECT id FROM u RETURNING id) \
         INSERT INTO report_versions (report_id, version_no, file_name, file_bytes, sha256, status) SELECT id, 1, 'f', 'x', 'x', 'pending' FROM r",
    )
    .bind(boss)
    .execute(&pool)
    .await
    .unwrap();
    let app = test_app(pool);
    let c = login_cookie(&app, "boss@x.com", &pw).await;
    for (path, id_field, total) in [("/api/hr/users", "id", 206), ("/api/hr/people", "id", 206), ("/api/reviews/pending", "versionId", 205)] {
        let mut seen = std::collections::HashSet::new();
        let mut url = path.to_string();
        loop {
            let page = get_json(&app, &url, &c).await;
            assert!(page.len() <= 100, "{path} returned {}", page.len());
            for row in &page {
                assert!(seen.insert(row[id_field].as_str().unwrap().to_string()), "{path} repeated a row");
            }
            if page.len() < 100 {
                break;
            }
            url = format!("{path}?after={}", page[99][id_field].as_str().unwrap());
        }
        assert_eq!(seen.len(), total, "{path}");
    }
}
