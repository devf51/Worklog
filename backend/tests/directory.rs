mod common;
use axum::{body::{to_bytes, Body}, http::{header, Method}, Router};
use common::*;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

async fn call(app: &Router, method: Method, path: &str, cookie: &str, body: Option<Value>) -> (u16, Value) {
    let mut b = req(method, path).header(header::COOKIE, cookie);
    let body = match body {
        Some(v) => {
            b = b.header(header::CONTENT_TYPE, "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(b.body(body).unwrap()).await.unwrap();
    let st = res.status().as_u16();
    let bytes = to_bytes(res.into_body(), 1 << 20).await.unwrap();
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

/// App + HR id + HR cookie.
async fn setup(pool: PgPool) -> (Router, Uuid, String) {
    let (hr, pw) = seed_user(&pool, "hr@x.com", "hr", None).await;
    let app = test_app(pool);
    let c = login_cookie(&app, "hr@x.com", &pw).await;
    (app, hr, c)
}

async fn new_user(app: &Router, c: &str, email: &str, extra: Value) -> Uuid {
    let mut b = json!({ "email": email, "name": email, "role": "employee" });
    b.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    let (st, v) = call(app, Method::POST, "/api/hr/users", c, Some(b)).await;
    assert_eq!(st, 201, "{v}");
    v["id"].as_str().unwrap().parse().unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn create_user_returns_temp_password_and_forces_change(pool: PgPool) {
    let (app, _, c) = setup(pool.clone()).await;
    let (st, v) = call(&app, Method::POST, "/api/hr/users", &c,
        Some(json!({ "email": "New@X.com", "name": "New", "role": "employee" }))).await;
    assert_eq!(st, 201);
    let pw = v["tempPassword"].as_str().unwrap().to_string();
    assert_eq!(pw.chars().count(), 16);
    let (email, must): (String, bool) = sqlx::query_as("SELECT email, must_change_password FROM users WHERE id = $1")
        .bind(v["id"].as_str().unwrap().parse::<Uuid>().unwrap()).fetch_one(&pool).await.unwrap();
    assert_eq!(email, "new@x.com");
    assert!(must);
    let nc = login_cookie(&app, "new@x.com", &pw).await;
    let (st, me) = call(&app, Method::GET, "/api/me", &nc, None).await;
    assert_eq!((st, me["mustChangePassword"].clone()), (200, json!(true)));
    let (st, _) = call(&app, Method::GET, "/api/hr/users", &nc, None).await;
    assert_eq!(st, 403);
}

#[sqlx::test(migrations = "./migrations")]
async fn duplicate_email_case_insensitive_is_email_taken(pool: PgPool) {
    let (app, _, c) = setup(pool).await;
    new_user(&app, &c, "dup@x.com", json!({})).await;
    let (st, v) = call(&app, Method::POST, "/api/hr/users", &c,
        Some(json!({ "email": "DUP@x.com", "name": "d", "role": "employee" }))).await;
    assert_eq!((st, v["error"].as_str()), (422, Some("EMAIL_TAKEN")));
    let b = new_user(&app, &c, "other@x.com", json!({})).await;
    let (st, v) = call(&app, Method::PATCH, &format!("/api/hr/users/{b}"), &c, Some(json!({ "email": "Dup@X.com" }))).await;
    assert_eq!((st, v["error"].as_str()), (422, Some("EMAIL_TAKEN")));
}

#[sqlx::test(migrations = "./migrations")]
async fn manager_cycle_and_self_manager_rejected(pool: PgPool) {
    let (app, _, c) = setup(pool).await;
    let a = new_user(&app, &c, "a@x.com", json!({})).await;
    let b = new_user(&app, &c, "b@x.com", json!({ "managerId": a })).await;
    let d = new_user(&app, &c, "d@x.com", json!({ "managerId": b })).await;
    for (id, mgr) in [(a, a), (a, b), (a, d)] {
        let (st, v) = call(&app, Method::PATCH, &format!("/api/hr/users/{id}"), &c, Some(json!({ "managerId": mgr }))).await;
        assert_eq!((st, v["error"].as_str()), (422, Some("MANAGER_CYCLE")), "{id} -> {mgr}");
    }
    let (st, _) = call(&app, Method::PATCH, &format!("/api/hr/users/{d}"), &c, Some(json!({ "managerId": a }))).await;
    assert_eq!(st, 200);
}

#[sqlx::test(migrations = "./migrations")]
async fn changing_manager_moves_pending_queue(pool: PgPool) {
    let (app, _, c) = setup(pool.clone()).await;
    let m1 = new_user(&app, &c, "m1@x.com", json!({})).await;
    let m2 = new_user(&app, &c, "m2@x.com", json!({})).await;
    let e = new_user(&app, &c, "e@x.com", json!({ "managerId": m1 })).await;
    let (r,): (Uuid,) = sqlx::query_as("INSERT INTO reports (owner_id) VALUES ($1) RETURNING id").bind(e).fetch_one(&pool).await.unwrap();
    sqlx::query("INSERT INTO report_versions (report_id, version_no, file_name, file_bytes, sha256, status) VALUES ($1, 1, 'a.pdf', 'x', 'h', 'pending')")
        .bind(r).execute(&pool).await.unwrap();
    let q = "SELECT count(*) FROM report_versions v JOIN reports r ON r.id = v.report_id JOIN users o ON o.id = r.owner_id \
             WHERE o.manager_id = $1 AND v.status = 'pending'";
    let count = |m: Uuid| { let pool = pool.clone(); async move { sqlx::query_as::<_, (i64,)>(q).bind(m).fetch_one(&pool).await.unwrap().0 } };
    assert_eq!((count(m1).await, count(m2).await), (1, 0));
    let (st, _) = call(&app, Method::PATCH, &format!("/api/hr/users/{e}"), &c, Some(json!({ "managerId": m2 }))).await;
    assert_eq!(st, 200);
    assert_eq!((count(m1).await, count(m2).await), (0, 1));
}

#[sqlx::test(migrations = "./migrations")]
async fn deactivate_returns_subordinate_count_and_revokes_sessions(pool: PgPool) {
    let (app, _, c) = setup(pool.clone()).await;
    let (m, pw) = seed_user(&pool, "m@x.com", "employee", None).await;
    seed_user(&pool, "s1@x.com", "employee", Some(m)).await;
    seed_user(&pool, "s2@x.com", "employee", Some(m)).await;
    let mc = login_cookie(&app, "m@x.com", &pw).await;
    assert_eq!(call(&app, Method::GET, "/api/me", &mc, None).await.0, 200);
    let (st, v) = call(&app, Method::PATCH, &format!("/api/hr/users/{m}"), &c, Some(json!({ "active": false }))).await;
    assert_eq!((st, v["subordinateCount"].clone()), (200, json!(2)));
    assert_eq!(call(&app, Method::GET, "/api/me", &mc, None).await.0, 401);
    let (n,): (i64,) = sqlx::query_as("SELECT count(*) FROM sessions WHERE user_id = $1").bind(m).fetch_one(&pool).await.unwrap();
    assert_eq!(n, 0);
    let (st, _) = call(&app, Method::PATCH, &format!("/api/hr/users/{m}"), &c, Some(json!({ "active": true }))).await;
    assert_eq!(st, 200);
}

#[sqlx::test(migrations = "./migrations")]
async fn hr_cannot_deactivate_self(pool: PgPool) {
    let (app, hr, c) = setup(pool).await;
    let (st, v) = call(&app, Method::PATCH, &format!("/api/hr/users/{hr}"), &c, Some(json!({ "active": false }))).await;
    assert_eq!((st, v["error"].as_str()), (422, Some("SELF_DEACTIVATE")));
}

#[sqlx::test(migrations = "./migrations")]
async fn hr_cannot_remove_own_hr_role(pool: PgPool) {
    let (app, hr, c) = setup(pool).await;
    let (st, v) = call(&app, Method::PATCH, &format!("/api/hr/users/{hr}"), &c, Some(json!({ "role": "employee" }))).await;
    assert_eq!((st, v["error"].as_str()), (422, Some("SELF_DEMOTE")));
}

#[sqlx::test(migrations = "./migrations")]
async fn reset_password_revokes_sessions_and_forces_change(pool: PgPool) {
    let (app, _, c) = setup(pool.clone()).await;
    let (u, pw) = seed_user(&pool, "u@x.com", "employee", None).await;
    let uc = login_cookie(&app, "u@x.com", &pw).await;
    let (st, v) = call(&app, Method::PATCH, &format!("/api/hr/users/{u}"), &c, Some(json!({ "resetPassword": true }))).await;
    assert_eq!(st, 200);
    let temp = v["tempPassword"].as_str().unwrap().to_string();
    assert_eq!(temp.chars().count(), 16);
    assert_eq!(call(&app, Method::GET, "/api/me", &uc, None).await.0, 401);
    let nc = login_cookie(&app, "u@x.com", &temp).await;
    let (_, me) = call(&app, Method::GET, "/api/me", &nc, None).await;
    assert_eq!(me["mustChangePassword"], true);
}

#[sqlx::test(migrations = "./migrations")]
async fn department_name_unique(pool: PgPool) {
    let (app, _, c) = setup(pool).await;
    let (st, _) = call(&app, Method::POST, "/api/hr/departments", &c, Some(json!({ "name": "Ops" }))).await;
    assert_eq!(st, 201);
    let (st, v) = call(&app, Method::POST, "/api/hr/departments", &c, Some(json!({ "name": "Ops" }))).await;
    assert_eq!((st, v["error"].as_str()), (422, Some("DEPARTMENT_NAME_TAKEN")));
    let (_, d) = call(&app, Method::POST, "/api/hr/departments", &c, Some(json!({ "name": "Dev" }))).await;
    let (st, v) = call(&app, Method::PATCH, &format!("/api/hr/departments/{}", d["id"].as_str().unwrap()), &c, Some(json!({ "name": "Ops" }))).await;
    assert_eq!((st, v["error"].as_str()), (422, Some("DEPARTMENT_NAME_TAKEN")));
}

#[sqlx::test(migrations = "./migrations")]
async fn delete_department_with_members_conflicts(pool: PgPool) {
    let (app, _, c) = setup(pool).await;
    let (_, d) = call(&app, Method::POST, "/api/hr/departments", &c, Some(json!({ "name": "Ops" }))).await;
    let did = d["id"].as_str().unwrap().to_string();
    let u = new_user(&app, &c, "u@x.com", json!({ "departmentId": did })).await;
    let (_, list) = call(&app, Method::GET, "/api/hr/departments", &c, None).await;
    assert_eq!((list[0]["name"].clone(), list[0]["memberCount"].clone()), (json!("Ops"), json!(1)));
    let (st, v) = call(&app, Method::DELETE, &format!("/api/hr/departments/{did}"), &c, None).await;
    assert_eq!((st, v["error"].as_str()), (409, Some("DEPARTMENT_NOT_EMPTY")));
    call(&app, Method::PATCH, &format!("/api/hr/users/{u}"), &c, Some(json!({ "departmentId": null }))).await;
    let (st, _) = call(&app, Method::DELETE, &format!("/api/hr/departments/{did}"), &c, None).await;
    assert_eq!(st, 204);
}

#[sqlx::test(migrations = "./migrations")]
async fn employee_calling_hr_routes_gets_404(pool: PgPool) {
    let (e, pw) = seed_user(&pool, "e@x.com", "employee", None).await;
    let app = test_app(pool);
    let c = login_cookie(&app, "e@x.com", &pw).await;
    let id = e.to_string();
    let calls = [
        (Method::GET, "/api/hr/users".to_string(), None),
        (Method::POST, "/api/hr/users".into(), Some(json!({ "email": "z@x.com", "name": "z", "role": "hr" }))),
        (Method::PATCH, format!("/api/hr/users/{id}"), Some(json!({ "role": "hr" }))),
        (Method::GET, format!("/api/hr/users/{id}/subordinates"), None),
        (Method::GET, "/api/hr/departments".into(), None),
        (Method::POST, "/api/hr/departments".into(), Some(json!({ "name": "X" }))),
        (Method::PATCH, format!("/api/hr/departments/{id}"), Some(json!({ "name": "X" }))),
        (Method::DELETE, format!("/api/hr/departments/{id}"), None),
    ];
    for (m, p, b) in calls {
        assert_eq!(call(&app, m.clone(), &p, &c, b).await.0, 404, "{m} {p}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn every_mutation_writes_audit_log(pool: PgPool) {
    let (app, hr, c) = setup(pool.clone()).await;
    let count = || { let pool = pool.clone(); async move { sqlx::query_as::<_, (i64,)>("SELECT count(*) FROM audit_log WHERE actor_id = $1").bind(hr).fetch_one(&pool).await.unwrap().0 } };
    let mut n = 0;
    let u = new_user(&app, &c, "u@x.com", json!({})).await;
    n += 1; assert_eq!(count().await, n, "create user");
    let up = format!("/api/hr/users/{u}");
    for (body, what) in [
        (json!({ "name": "Renamed" }), "update"),
        (json!({ "active": false }), "deactivate"),
        (json!({ "active": true }), "activate"),
        (json!({ "resetPassword": true }), "reset"),
    ] {
        assert_eq!(call(&app, Method::PATCH, &up, &c, Some(body)).await.0, 200);
        n += 1; assert_eq!(count().await, n, "{what}");
    }
    let (_, d) = call(&app, Method::POST, "/api/hr/departments", &c, Some(json!({ "name": "Ops" }))).await;
    n += 1; assert_eq!(count().await, n, "create dept");
    let dp = format!("/api/hr/departments/{}", d["id"].as_str().unwrap());
    call(&app, Method::PATCH, &dp, &c, Some(json!({ "name": "Ops2" }))).await;
    n += 1; assert_eq!(count().await, n, "rename dept");
    call(&app, Method::DELETE, &dp, &c, None).await;
    n += 1; assert_eq!(count().await, n, "delete dept");
}

#[sqlx::test(migrations = "./migrations")]
async fn patch_with_invalid_field_changes_nothing(pool: PgPool) {
    let (app, hr, c) = setup(pool.clone()).await;
    let (st, v) = call(&app, Method::PATCH, &format!("/api/hr/users/{hr}"), &c,
        Some(json!({ "name": "X", "active": false, "resetPassword": true }))).await;
    assert_eq!((st, v["error"].as_str()), (422, Some("SELF_DEACTIVATE")));
    let (name, active): (String, bool) = sqlx::query_as("SELECT name, active FROM users WHERE id = $1").bind(hr).fetch_one(&pool).await.unwrap();
    assert_eq!((name.as_str(), active), ("hr@x.com", true));
    let (n,): (i64,) = sqlx::query_as("SELECT count(*) FROM audit_log").fetch_one(&pool).await.unwrap();
    assert_eq!(n, 0);
    assert_eq!(call(&app, Method::GET, "/api/me", &c, None).await.0, 200);
}

#[sqlx::test(migrations = "./migrations")]
async fn concurrent_opposite_manager_changes_cannot_create_cycle(pool: PgPool) {
    let (_, hr, _) = setup(pool.clone()).await;
    for _ in 0..5 {
        sqlx::query("UPDATE users SET manager_id = NULL").execute(&pool).await.unwrap();
        let (a, _) = seed_user(&pool, &format!("a{}@x.com", Uuid::new_v4()), "employee", None).await;
        let (b, _) = seed_user(&pool, &format!("b{}@x.com", Uuid::new_v4()), "employee", None).await;
        let patch = |m| worklog_backend::directory::UserPatch { manager_id: Some(Some(m)), ..Default::default() };
        let (r1, r2) = tokio::join!(
            worklog_backend::directory::update_user(&pool, hr, a, patch(b)),
            worklog_backend::directory::update_user(&pool, hr, b, patch(a)),
        );
        let oks = r1.is_ok() as u8 + r2.is_ok() as u8;
        let cycles = [&r1, &r2].iter().filter(|r| matches!(r, Err(worklog_backend::error::AppError::ManagerCycle))).count();
        assert_eq!((oks, cycles), (1, 1));
        let (both,): (i64,) = sqlx::query_as("SELECT count(*) FROM users WHERE id IN ($1, $2) AND manager_id IS NOT NULL")
            .bind(a).bind(b).fetch_one(&pool).await.unwrap();
        assert_eq!(both, 1);
    }
}
