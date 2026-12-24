mod common;
use axum::{body::{to_bytes, Body}, http::{header, HeaderMap, Method}, Router};
use futures_util::StreamExt;
use common::*;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;
use worklog_backend::{
    error::AppError,
    model::{Actor, Role},
    reports,
};

const BOUNDARY: &str = "XTESTBOUNDARY";

fn pdf(text: &str) -> Vec<u8> {
    format!("%PDF-1.4\n{text}\n%%EOF").into_bytes()
}

fn multipart(file_name: &str, bytes: &[u8]) -> Vec<u8> {
    let mut b = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\nContent-Type: application/pdf\r\n\r\n"
    )
    .into_bytes();
    b.extend_from_slice(bytes);
    b.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    b
}

async fn send(app: &Router, method: Method, path: &str, cookie: &str, body: Option<(&str, Vec<u8>)>) -> (u16, HeaderMap, Vec<u8>) {
    let mut b = req(method, path).header(header::COOKIE, cookie);
    let body = match body {
        Some((ct, bytes)) => {
            b = b.header(header::CONTENT_TYPE, ct);
            Body::from(bytes)
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(b.body(body).unwrap()).await.unwrap();
    let st = res.status().as_u16();
    let headers = res.headers().clone();
    (st, headers, to_bytes(res.into_body(), 64 << 20).await.unwrap().to_vec())
}

async fn call(app: &Router, method: Method, path: &str, cookie: &str, json_body: Option<Value>) -> (u16, Value) {
    let body = json_body.map(|v| ("application/json", v.to_string().into_bytes()));
    let (st, _, bytes) = send(app, method, path, cookie, body).await;
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

async fn upload(app: &Router, cookie: &str, name: &str, bytes: &[u8]) -> (u16, Value) {
    let ct = format!("multipart/form-data; boundary={BOUNDARY}");
    let (st, _, b) = send(app, Method::POST, "/api/reports", cookie, Some((&ct, multipart(name, bytes)))).await;
    (st, serde_json::from_slice(&b).unwrap_or(Value::Null))
}

async fn new_version(app: &Router, cookie: &str, report: &str, bytes: &[u8]) -> (u16, Value) {
    let ct = format!("multipart/form-data; boundary={BOUNDARY}");
    let path = format!("/api/reports/{report}/versions");
    let (st, _, b) = send(app, Method::POST, &path, cookie, Some((&ct, multipart("v.pdf", bytes)))).await;
    (st, serde_json::from_slice(&b).unwrap_or(Value::Null))
}

fn id(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap().to_string()
}

struct W {
    app: Router,
    pool: PgPool,
    alice: Uuid,
    bob: Uuid,
    carol: Uuid,
    a: String, // alice cookie
    b: String, // bob cookie
    c: String, // carol (HR) cookie
    d: String, // dan cookie
}

async fn world(pool: PgPool) -> W {
    let (bob, pw) = seed_user(&pool, "bob@x.com", "employee", None).await;
    let (alice, _) = seed_user(&pool, "alice@x.com", "employee", Some(bob)).await;
    let (carol, _) = seed_user(&pool, "carol@x.com", "hr", None).await;
    seed_user(&pool, "dan@x.com", "employee", None).await;
    let app = test_app(pool.clone());
    let a = login_cookie(&app, "alice@x.com", &pw).await;
    let b = login_cookie(&app, "bob@x.com", &pw).await;
    let c = login_cookie(&app, "carol@x.com", &pw).await;
    let d = login_cookie(&app, "dan@x.com", &pw).await;
    W { app, pool, alice, bob, carol, a, b, c, d }
}

fn actor(id: Uuid, role: Role) -> Actor {
    Actor { id, role, active: true }
}

async fn count(pool: &PgPool, table: &str) -> i64 {
    let sql = format!("SELECT count(*) FROM {table}");
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).fetch_one(pool).await.unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn upload_creates_version_one_pending(pool: PgPool) {
    let w = world(pool).await;
    let (st, v) = upload(&w.app, &w.a, "r.pdf", &pdf("one")).await;
    assert_eq!(st, 201, "{v}");
    let (st, _, raw) = send(&w.app, Method::GET, "/api/reports/mine", &w.a, None).await;
    assert_eq!(st, 200);
    let text = String::from_utf8(raw.clone()).unwrap();
    assert!(!text.to_lowercase().contains("filebytes") && !text.contains("file_bytes"));
    let rows: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert_eq!(rows[0]["reportId"], v["reportId"]);
    assert_eq!(rows[0]["latest"]["versionNo"], 1);
    assert_eq!(rows[0]["latest"]["status"], "pending");
    assert_eq!(rows[0]["latest"]["fileName"], "r.pdf");
    assert!(rows[0]["latestConfirmed"].is_null());
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE action = 'upload' AND actor_id = $1")
        .bind(w.alice).fetch_one(&w.pool).await.unwrap();
    assert_eq!(n, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn upload_non_pdf_named_pdf_is_422_and_stores_nothing(pool: PgPool) {
    let w = world(pool).await;
    let (st, v) = upload(&w.app, &w.a, "evil.pdf", b"hello, not a pdf").await;
    assert_eq!((st, v["error"].as_str()), (422, Some("NOT_PDF")));
    assert_eq!(count(&w.pool, "reports").await, 0);
    assert_eq!(count(&w.pool, "report_versions").await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn upload_over_limit_is_413_and_stores_nothing(pool: PgPool) {
    let w = world(pool).await;
    for size in [20 * 1024 * 1024 + 1, 21 * 1024 * 1024] {
        let mut big = b"%PDF".to_vec();
        big.resize(size, 0);
        let (st, v) = upload(&w.app, &w.a, "big.pdf", &big).await;
        assert_eq!((st, v["error"].as_str()), (413, Some("TOO_LARGE")), "size {size}");
    }
    assert_eq!(count(&w.pool, "reports").await, 0);
    assert_eq!(count(&w.pool, "report_versions").await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn add_version_increments_and_auto_withdraws_pending(pool: PgPool) {
    let w = world(pool).await;
    let (_, v) = upload(&w.app, &w.a, "r.pdf", &pdf("1")).await;
    let r = id(&v, "reportId");
    assert_eq!(new_version(&w.app, &w.a, &r, &pdf("2")).await.0, 201);
    assert_eq!(new_version(&w.app, &w.a, &r, &pdf("3")).await.0, 201);
    // non-owner cannot add
    assert_eq!(new_version(&w.app, &w.d, &r, &pdf("x")).await.0, 404);
    let (st, vs) = call(&w.app, Method::GET, &format!("/api/reports/{r}/versions"), &w.a, None).await;
    assert_eq!(st, 200);
    let got: Vec<(i64, &str)> = vs.as_array().unwrap().iter()
        .map(|x| (x["versionNo"].as_i64().unwrap(), x["status"].as_str().unwrap())).collect();
    assert_eq!(got, vec![(3, "pending"), (2, "withdrawn"), (1, "withdrawn")]);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE action = 'withdraw'")
        .fetch_one(&w.pool).await.unwrap();
    let m: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE action = 'add_version'")
        .fetch_one(&w.pool).await.unwrap();
    assert_eq!((n, m), (2, 2));
}

#[sqlx::test(migrations = "./migrations")]
async fn new_version_after_confirmed_keeps_old_visible_to_hr(pool: PgPool) {
    let w = world(pool).await;
    let (_, v) = upload(&w.app, &w.a, "r.pdf", &pdf("1")).await;
    let (r, v1) = (id(&v, "reportId"), id(&v, "versionId"));
    assert_eq!(call(&w.app, Method::POST, &format!("/api/versions/{v1}/confirm"), &w.b, None).await.0, 204);
    assert_eq!(new_version(&w.app, &w.a, &r, &pdf("2")).await.0, 201);
    let rows = reports::list_confirmed_reports_of(&w.pool, &actor(w.carol, Role::Hr), w.alice).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].latest.version_no, 1);
    assert_eq!(rows[0].latest_confirmed.as_ref().unwrap().id.to_string(), v1);
    let (st, vs) = call(&w.app, Method::GET, &format!("/api/reports/{r}/versions"), &w.c, None).await;
    assert_eq!(st, 200);
    assert_eq!(vs.as_array().unwrap().len(), 1);
    assert_eq!(vs[0]["status"], "confirmed");
    // owner sees confirmed + pending
    let (_, vs) = call(&w.app, Method::GET, &format!("/api/reports/{r}/versions"), &w.a, None).await;
    assert_eq!(vs.as_array().unwrap().len(), 2);
}

#[sqlx::test(migrations = "./migrations")]
async fn withdraw_only_owner_only_pending(pool: PgPool) {
    let w = world(pool).await;
    let (_, v) = upload(&w.app, &w.a, "r.pdf", &pdf("1")).await;
    let p = format!("/api/versions/{}/withdraw", id(&v, "versionId"));
    assert_eq!(call(&w.app, Method::POST, &p, &w.b, None).await.0, 404);
    assert_eq!(call(&w.app, Method::POST, &p, &w.c, None).await.0, 404);
    assert_eq!(call(&w.app, Method::POST, &p, &w.a, None).await.0, 204);
    let (st, e) = call(&w.app, Method::POST, &p, &w.a, None).await;
    assert_eq!((st, e["error"].as_str()), (409, Some("NOT_PENDING")));
}

#[sqlx::test(migrations = "./migrations")]
async fn confirm_only_direct_manager_hr_gets_404(pool: PgPool) {
    let w = world(pool).await;
    let (_, v) = upload(&w.app, &w.a, "r.pdf", &pdf("1")).await;
    let vid = id(&v, "versionId");
    let p = format!("/api/versions/{vid}/confirm");
    for c in [&w.c, &w.d, &w.a] {
        assert_eq!(call(&w.app, Method::POST, &p, c, None).await.0, 404);
    }
    assert_eq!(call(&w.app, Method::POST, &p, &w.b, None).await.0, 204);
    let (_, vs) = call(&w.app, Method::GET, &format!("/api/reports/{}/versions", id(&v, "reportId")), &w.a, None).await;
    assert_eq!(vs[0]["status"], "confirmed");
    assert_eq!(vs[0]["reviewerName"], "bob@x.com");
    assert!(!vs[0]["reviewedAt"].is_null());
}

#[sqlx::test(migrations = "./migrations")]
async fn reject_requires_ten_chars(pool: PgPool) {
    let w = world(pool).await;
    let (_, v) = upload(&w.app, &w.a, "r.pdf", &pdf("1")).await;
    let p = format!("/api/versions/{}/reject", id(&v, "versionId"));
    for short in ["123456789", "   123456789   ", &"ก".repeat(9), ""] {
        let (st, e) = call(&w.app, Method::POST, &p, &w.b, Some(json!({ "comment": short }))).await;
        assert_eq!((st, e["error"].as_str()), (422, Some("COMMENT_TOO_SHORT")), "{short:?}");
    }
    // non-manager still gets 404, not 422
    assert_eq!(call(&w.app, Method::POST, &p, &w.d, Some(json!({ "comment": "x" }))).await.0, 404);
    let ten = "ก".repeat(10); // 30 bytes, 10 chars
    assert_eq!(call(&w.app, Method::POST, &p, &w.b, Some(json!({ "comment": ten }))).await.0, 204);
    let (_, vs) = call(&w.app, Method::GET, &format!("/api/reports/{}/versions", id(&v, "reportId")), &w.a, None).await;
    assert_eq!(vs[0]["status"], "rejected");
    assert_eq!(vs[0]["reviewComment"], ten);
}

#[sqlx::test(migrations = "./migrations")]
async fn confirm_twice_second_is_409(pool: PgPool) {
    let w = world(pool).await;
    let (_, v) = upload(&w.app, &w.a, "r.pdf", &pdf("1")).await;
    let p = format!("/api/versions/{}/confirm", id(&v, "versionId"));
    assert_eq!(call(&w.app, Method::POST, &p, &w.b, None).await.0, 204);
    let (st, e) = call(&w.app, Method::POST, &p, &w.b, None).await;
    assert_eq!((st, e["error"].as_str()), (409, Some("NOT_PENDING")));
}

#[sqlx::test(migrations = "./migrations")]
async fn confirm_and_withdraw_concurrently_exactly_one_wins(pool: PgPool) {
    let w = world(pool).await;
    for _ in 0..5 {
        let (_, vid) = reports::upload(&w.pool, &actor(w.alice, Role::Employee), "r.pdf", &pdf("1")).await.unwrap();
        let (a, b) = (actor(w.alice, Role::Employee), actor(w.bob, Role::Employee));
        let (x, y) = tokio::join!(reports::confirm(&w.pool, &b, vid), reports::withdraw(&w.pool, &a, vid));
        assert!(x.is_ok() != y.is_ok(), "{x:?} {y:?}");
        assert!(matches!(x.as_ref().err().or(y.as_ref().err()), Some(AppError::NotPending)));
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn hr_sees_only_confirmed_in_portfolio_and_versions(pool: PgPool) {
    let w = world(pool).await;
    let (_, v1) = upload(&w.app, &w.a, "a.pdf", &pdf("1")).await;
    let (_, v2) = upload(&w.app, &w.a, "b.pdf", &pdf("2")).await;
    call(&w.app, Method::POST, &format!("/api/versions/{}/confirm", id(&v1, "versionId")), &w.b, None).await;
    let hr = actor(w.carol, Role::Hr);
    let rows = reports::list_confirmed_reports_of(&w.pool, &hr, w.alice).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].report_id.to_string(), id(&v1, "reportId"));
    let r2: Uuid = id(&v2, "reportId").parse().unwrap();
    assert!(matches!(reports::versions_of(&w.pool, &hr, r2).await, Err(AppError::NotFound)));
    assert_eq!(reports::versions_of(&w.pool, &hr, id(&v1, "reportId").parse().unwrap()).await.unwrap().len(), 1);
    // an unrelated employee gets nothing
    assert!(matches!(
        reports::list_confirmed_reports_of(&w.pool, &actor(Uuid::new_v4(), Role::Employee), w.alice).await,
        Err(AppError::NotFound)
    ));
}

#[sqlx::test(migrations = "./migrations")]
async fn hr_get_file_of_pending_is_404(pool: PgPool) {
    let w = world(pool).await;
    let (_, v) = upload(&w.app, &w.a, "a.pdf", &pdf("1")).await;
    let p = format!("/api/versions/{}/file", id(&v, "versionId"));
    assert_eq!(send(&w.app, Method::GET, &p, &w.c, None).await.0, 404);
    assert_eq!(send(&w.app, Method::GET, &p, &w.d, None).await.0, 404);
    call(&w.app, Method::POST, &format!("/api/versions/{}/confirm", id(&v, "versionId")), &w.b, None).await;
    assert_eq!(send(&w.app, Method::GET, &p, &w.c, None).await.0, 200);
}

#[sqlx::test(migrations = "./migrations")]
async fn manager_get_file_of_pending_is_200_pdf(pool: PgPool) {
    let w = world(pool).await;
    let bytes = pdf("manager reads me");
    let (_, v) = upload(&w.app, &w.a, "a.pdf", &bytes).await;
    let (st, h, body) = send(&w.app, Method::GET, &format!("/api/versions/{}/file", id(&v, "versionId")), &w.b, None).await;
    assert_eq!(st, 200);
    assert_eq!(h[header::CONTENT_TYPE], "application/pdf");
    assert_eq!(body, bytes);
}

#[sqlx::test(migrations = "./migrations")]
async fn pending_queue_oldest_first_with_previous_rejection(pool: PgPool) {
    let w = world(pool).await;
    let (_, r1) = upload(&w.app, &w.a, "first.pdf", &pdf("1")).await;
    let (_, r2) = upload(&w.app, &w.a, "second.pdf", &pdf("2")).await;
    let comment = "please fix the totals";
    let rej = format!("/api/versions/{}/reject", id(&r1, "versionId"));
    assert_eq!(call(&w.app, Method::POST, &rej, &w.b, Some(json!({ "comment": comment }))).await.0, 204);
    assert_eq!(new_version(&w.app, &w.a, &id(&r1, "reportId"), &pdf("1b")).await.0, 201);
    let (st, q) = call(&w.app, Method::GET, "/api/reviews/pending", &w.b, None).await;
    assert_eq!(st, 200);
    let q = q.as_array().unwrap();
    assert_eq!(q.len(), 2);
    assert_eq!(q[0]["reportId"], r2["reportId"]);
    assert!(q[0]["previousRejection"].is_null());
    assert_eq!(q[1]["reportId"], r1["reportId"]);
    assert_eq!(q[1]["versionNo"], 2);
    assert_eq!(q[1]["previousRejection"], comment);
    assert_eq!(q[1]["ownerName"], "alice@x.com");
    for c in [&w.a, &w.d] {
        let (_, q) = call(&w.app, Method::GET, "/api/reviews/pending", c, None).await;
        assert_eq!(q.as_array().unwrap().len(), 0);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn team_lists_direct_reports_with_pending_count(pool: PgPool) {
    let w = world(pool).await;
    let (_, v) = upload(&w.app, &w.a, "a.pdf", &pdf("1")).await;
    upload(&w.app, &w.a, "b.pdf", &pdf("2")).await;
    let (st, t) = call(&w.app, Method::GET, "/api/team", &w.b, None).await;
    assert_eq!(st, 200);
    assert_eq!(t, json!([{ "id": w.alice.to_string(), "name": "alice@x.com", "pendingCount": 2 }]));
    call(&w.app, Method::POST, &format!("/api/versions/{}/confirm", id(&v, "versionId")), &w.b, None).await;
    let (_, t) = call(&w.app, Method::GET, "/api/team", &w.b, None).await;
    assert_eq!(t[0]["pendingCount"], 1);
    let p = format!("/api/team/{}/reports", w.alice);
    let (st, rows) = call(&w.app, Method::GET, &p, &w.b, None).await;
    assert_eq!((st, rows.as_array().unwrap().len()), (200, 2));
    assert_eq!(call(&w.app, Method::GET, &p, &w.d, None).await.0, 404);
    // HR who is not the direct manager is refused on the team route
    assert_eq!(call(&w.app, Method::GET, &p, &w.c, None).await.0, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn file_route_headers_inline_and_attachment(pool: PgPool) {
    let w = world(pool).await;
    let (_, v) = upload(&w.app, &w.a, "a.pdf", &pdf("1")).await;
    let base = format!("/api/versions/{}/file", id(&v, "versionId"));
    let (_, h, _) = send(&w.app, Method::GET, &base, &w.a, None).await;
    assert_eq!(h[header::CONTENT_TYPE], "application/pdf");
    assert_eq!(h["x-content-type-options"], "nosniff");
    assert_eq!(h[header::CACHE_CONTROL], "private, no-store");
    assert_eq!(h[header::CONTENT_DISPOSITION], "attachment; filename=\"a.pdf\"; filename*=UTF-8''a.pdf");
    let (_, h, _) = send(&w.app, Method::GET, &format!("{base}?inline=1"), &w.a, None).await;
    assert_eq!(h[header::CONTENT_DISPOSITION], "inline; filename=\"a.pdf\"; filename*=UTF-8''a.pdf");
}

#[sqlx::test(migrations = "./migrations")]
async fn me_pending_review_count_matches_queue(pool: PgPool) {
    let w = world(pool).await;
    let (eve, _) = seed_user(&w.pool, "eve@x.com", "employee", Some(w.bob)).await;
    let eve_a = actor(eve, Role::Employee);
    reports::upload(&w.pool, &eve_a, "e.pdf", &pdf("e")).await.unwrap();
    upload(&w.app, &w.a, "a.pdf", &pdf("1")).await;
    upload(&w.app, &w.a, "b.pdf", &pdf("2")).await;
    sqlx::query("UPDATE users SET active = false WHERE id = $1").bind(eve).execute(&w.pool).await.unwrap();
    let (_, q) = call(&w.app, Method::GET, "/api/reviews/pending", &w.b, None).await;
    let (_, me) = call(&w.app, Method::GET, "/api/me", &w.b, None).await;
    assert_eq!(q.as_array().unwrap().len(), 2);
    assert_eq!(me["pendingReviewCount"], 2);
}

#[sqlx::test(migrations = "./migrations")]
async fn reject_comment_has_an_upper_bound(pool: PgPool) {
    let w = world(pool).await;
    let (_, v) = upload(&w.app, &w.a, "r.pdf", &pdf("1")).await;
    let p = format!("/api/versions/{}/reject", id(&v, "versionId"));
    let (st, e) = call(&w.app, Method::POST, &p, &w.b, Some(json!({ "comment": "ก".repeat(2001) }))).await;
    assert_eq!((st, e["error"].as_str()), (422, Some("COMMENT_TOO_LONG")));
    assert_eq!(call(&w.app, Method::POST, &p, &w.b, Some(json!({ "comment": "ก".repeat(2000) }))).await.0, 204);
}

#[sqlx::test(migrations = "./migrations")]
async fn an_owner_cannot_store_more_than_the_version_quota(pool: PgPool) {
    let w = world(pool).await;
    let alice = actor(w.alice, Role::Employee);
    let (report, _) = reports::upload(&w.pool, &alice, "r.pdf", &pdf("1")).await.unwrap();
    for _ in 1..reports::MAX_VERSIONS_PER_OWNER {
        reports::add_version(&w.pool, &alice, report, "r.pdf", &pdf("1")).await.unwrap();
    }
    let r = reports::add_version(&w.pool, &alice, report, "r.pdf", &pdf("1")).await;
    assert!(matches!(r, Err(AppError::QuotaExceeded)), "{r:?}");
    let r = reports::upload(&w.pool, &alice, "r.pdf", &pdf("1")).await;
    assert!(matches!(r, Err(AppError::QuotaExceeded)), "{r:?}");
    // another owner is unaffected
    assert!(reports::upload(&w.pool, &actor(w.bob, Role::Employee), "r.pdf", &pdf("1")).await.is_ok());
}

#[sqlx::test(migrations = "./migrations")]
async fn an_owner_cannot_store_more_than_the_byte_quota(pool: PgPool) {
    let w = world(pool).await;
    let alice = actor(w.alice, Role::Employee);
    let (report, _) = reports::upload(&w.pool, &alice, "r.pdf", &pdf("1")).await.unwrap();
    sqlx::query(
        "INSERT INTO report_versions (report_id, version_no, file_name, file_bytes, sha256, status) \
         VALUES ($1, 2, 'big.pdf', convert_to(repeat('x', $2), 'UTF8'), 'x', 'withdrawn')",
    )
    .bind(report)
    .bind((reports::MAX_BYTES_PER_OWNER - 1024) as i32)
    .execute(&w.pool)
    .await
    .unwrap();
    let r = reports::add_version(&w.pool, &alice, report, "r.pdf", &[b"%PDF".as_slice(), &[b'x'; 4096]].concat()).await;
    assert!(matches!(r, Err(AppError::QuotaExceeded)), "{r:?}");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_manager_reassigned_mid_request_cannot_confirm(pool: PgPool) {
    let w = world(pool).await;
    let (_, vid) = reports::upload(&w.pool, &actor(w.alice, Role::Employee), "r.pdf", &pdf("1")).await.unwrap();
    // HR is moving Alice to another team: the owner row is locked until that transaction commits.
    let mut tx = w.pool.begin().await.unwrap();
    sqlx::query("UPDATE users SET manager_id = NULL WHERE id = $1").bind(w.alice).execute(&mut *tx).await.unwrap();
    let (p, bob) = (w.pool.clone(), actor(w.bob, Role::Employee));
    let confirm = tokio::spawn(async move { reports::confirm(&p, &bob, vid).await });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    tx.commit().await.unwrap();
    let r = confirm.await.unwrap();
    assert!(matches!(r, Err(AppError::NotFound)), "{r:?}");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_manager_reassigned_mid_request_cannot_download(pool: PgPool) {
    let w = world(pool).await;
    let (_, vid) = reports::upload(&w.pool, &actor(w.alice, Role::Employee), "r.pdf", &pdf("1")).await.unwrap();
    let mut tx = w.pool.begin().await.unwrap();
    sqlx::query("UPDATE users SET manager_id = NULL WHERE id = $1").bind(w.alice).execute(&mut *tx).await.unwrap();
    let (p, bob) = (w.pool.clone(), actor(w.bob, Role::Employee));
    let get = tokio::spawn(async move { reports::get_file(&p, &bob, vid).await });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    tx.commit().await.unwrap();
    let r = get.await.unwrap();
    assert!(matches!(r, Err(AppError::NotFound)), "{:?}", r.map(|f| f.0));
}

#[sqlx::test(migrations = "./migrations")]
async fn a_large_file_downloads_in_chunks_with_its_length(pool: PgPool) {
    let w = world(pool).await;
    // 3.5 MiB of non-repeating bytes, so a wrong offset cannot go unnoticed.
    let mut bytes = b"%PDF".to_vec();
    bytes.extend((0u32..917_504).flat_map(u32::to_le_bytes));
    let (st, v) = upload(&w.app, &w.a, "big.pdf", &bytes).await;
    assert_eq!(st, 201);

    let path = format!("/api/versions/{}/file", id(&v, "versionId"));
    let res = w.app.clone().oneshot(req(Method::GET, &path).header(header::COOKIE, &w.a).body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.headers()[header::CONTENT_LENGTH], bytes.len().to_string().as_str());
    let frames: Vec<_> = res.into_body().into_data_stream().map(Result::unwrap).collect().await;
    assert!(frames.iter().all(|f| f.len() <= 1 << 20), "a frame holds more than one chunk");
    assert_eq!(frames.concat(), bytes);
}
