mod common;
use axum::{body::{to_bytes, Body}, http::{header, Method}, Router};
use common::*;
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

async fn get(app: &Router, path: &str, cookie: &str) -> (u16, Value) {
    let res = app.clone().oneshot(req(Method::GET, path).header(header::COOKIE, cookie).body(Body::empty()).unwrap()).await.unwrap();
    let st = res.status().as_u16();
    (st, serde_json::from_slice(&to_bytes(res.into_body(), 1 << 20).await.unwrap()).unwrap_or(Value::Null))
}

/// Inserts a report for `owner` with versions (status, uploaded days ago, reviewed days ago), version_no 1..n.
async fn report(pool: &PgPool, owner: Uuid, versions: &[(&str, i32, Option<i32>)]) {
    let (rid,): (Uuid,) = sqlx::query_as("INSERT INTO reports (owner_id) VALUES ($1) RETURNING id").bind(owner).fetch_one(pool).await.unwrap();
    for (i, (status, up, rev)) in versions.iter().enumerate() {
        sqlx::query(
            "INSERT INTO report_versions (report_id, version_no, file_name, file_bytes, sha256, status, uploaded_at, reviewed_at) \
             VALUES ($1, $2, 'r.pdf', 'x', 'h', $3, now() - make_interval(days => $4), now() - make_interval(days => $5))",
        )
        .bind(rid).bind(i as i32 + 1).bind(status).bind(up).bind(rev.map(|r| r))
        .execute(pool).await.unwrap();
    }
}

async fn world(pool: PgPool) -> (Router, String) {
    let (_, pw) = seed_user(&pool, "hr@x.com", "hr", None).await;
    let app = test_app(pool);
    let c = login_cookie(&app, "hr@x.com", &pw).await;
    (app, c)
}

fn find<'a>(v: &'a Value, name: &str) -> &'a Value {
    v.as_array().unwrap().iter().find(|p| p["name"] == name).unwrap_or_else(|| panic!("{name} missing in {v}"))
}

#[sqlx::test(migrations = "./migrations")]
async fn counts_pending_and_rejected_with_oldest_days(pool: PgPool) {
    let (app, c) = world(pool.clone()).await;
    let (u, _) = seed_user(&pool, "u@x.com", "employee", None).await;
    report(&pool, u, &[("pending", 5, None)]).await;
    report(&pool, u, &[("pending", 9, None)]).await;
    report(&pool, u, &[("rejected", 12, Some(7))]).await;
    report(&pool, u, &[("rejected", 20, Some(3))]).await;
    report(&pool, u, &[("withdrawn", 30, Some(30))]).await;
    report(&pool, u, &[("confirmed", 30, Some(29))]).await;
    let (st, v) = get(&app, "/api/hr/people", &c).await;
    assert_eq!(st, 200);
    let p = find(&v, "u@x.com");
    assert_eq!((p["pendingCount"].as_i64(), p["pendingOldestDays"].as_i64()), (Some(2), Some(9)));
    assert_eq!((p["rejectedCount"].as_i64(), p["rejectedOldestDays"].as_i64()), (Some(2), Some(7)));
    let hr = find(&v, "hr@x.com");
    assert!(hr["pendingOldestDays"].is_null() && hr["rejectedOldestDays"].is_null());
}

#[sqlx::test(migrations = "./migrations")]
async fn rejected_then_resubmitted_moves_from_rejected_to_pending(pool: PgPool) {
    let (app, c) = world(pool.clone()).await;
    let (u, _) = seed_user(&pool, "u@x.com", "employee", None).await;
    report(&pool, u, &[("rejected", 10, Some(8)), ("pending", 1, None)]).await;
    let (_, v) = get(&app, "/api/hr/people", &c).await;
    let p = find(&v, "u@x.com");
    assert_eq!((p["pendingCount"].as_i64(), p["pendingOldestDays"].as_i64()), (Some(1), Some(1)));
    assert_eq!((p["rejectedCount"].as_i64(), p["rejectedOldestDays"].as_i64()), (Some(0), None));
}

#[sqlx::test(migrations = "./migrations")]
async fn sorted_by_name_and_has_no_confirmed_count_field(pool: PgPool) {
    let (app, c) = world(pool.clone()).await;
    let (u, _) = seed_user(&pool, "b@x.com", "employee", None).await;
    seed_user(&pool, "a@x.com", "employee", None).await;
    report(&pool, u, &[("confirmed", 3, Some(2))]).await;
    let (st, v) = get(&app, "/api/hr/people?sort=pending", &c).await;
    assert_eq!(st, 200);
    let names: Vec<&str> = v.as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["a@x.com", "b@x.com", "hr@x.com"]);
    assert!(!v.to_string().to_lowercase().contains("confirmed"));
}

#[sqlx::test(migrations = "./migrations")]
async fn department_filter_and_inactive_hidden_by_default(pool: PgPool) {
    let (app, c) = world(pool.clone()).await;
    let (d,): (Uuid,) = sqlx::query_as("INSERT INTO departments (name) VALUES ('Ops') RETURNING id").fetch_one(&pool).await.unwrap();
    let (u1, _) = seed_user(&pool, "in@x.com", "employee", None).await;
    let (u2, _) = seed_user(&pool, "gone@x.com", "employee", None).await;
    seed_user(&pool, "other@x.com", "employee", None).await;
    sqlx::query("UPDATE users SET department_id = $1 WHERE id IN ($2, $3)").bind(d).bind(u1).bind(u2).execute(&pool).await.unwrap();
    sqlx::query("UPDATE users SET active = false WHERE id = $1").bind(u2).execute(&pool).await.unwrap();
    let (_, v) = get(&app, &format!("/api/hr/people?department={d}"), &c).await;
    assert_eq!(v.as_array().unwrap().len(), 1);
    assert_eq!(v[0]["departmentName"], "Ops");
    let (_, v) = get(&app, &format!("/api/hr/people?department={d}&includeInactive=true"), &c).await;
    assert_eq!(v.as_array().unwrap().len(), 2);
    assert_eq!(find(&v, "gone@x.com")["active"], false);
}

#[sqlx::test(migrations = "./migrations")]
async fn name_query_escapes_wildcards(pool: PgPool) {
    let (app, c) = world(pool.clone()).await;
    seed_user(&pool, "500", "employee", None).await;
    seed_user(&pool, "50%off", "employee", None).await;
    let (_, v) = get(&app, "/api/hr/people?q=50%25", &c).await;
    let names: Vec<&str> = v.as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["50%off"]);
}

#[sqlx::test(migrations = "./migrations")]
async fn employee_gets_404(pool: PgPool) {
    let (_, pw) = seed_user(&pool, "e@x.com", "employee", None).await;
    let (u, _) = seed_user(&pool, "u@x.com", "employee", None).await;
    let app = test_app(pool);
    let c = login_cookie(&app, "e@x.com", &pw).await;
    assert_eq!(get(&app, "/api/hr/people", &c).await.0, 404);
    assert_eq!(get(&app, &format!("/api/hr/people/{u}/reports"), &c).await.0, 404);
}
