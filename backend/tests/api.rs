use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;
use worklog::{app, connect, hash_password, AppState};

pub struct T {
    pub app: Router,
    pub db: sqlx::PgPool,
}

pub async fn setup() -> T {
    dotenvy::from_path("../.env").ok();
    let db = connect(&std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL")).await;
    let dir = std::env::temp_dir().join("worklog-test-uploads");
    std::fs::create_dir_all(&dir).unwrap();
    let st = AppState { db: db.clone(), upload_dir: dir.to_string_lossy().into() };
    T { app: app(st), db }
}

impl T {
    /// สร้างผู้ใช้ชื่อสุ่ม (ไม่ชนกันระหว่าง test ที่รันขนาน) คืน (id, username)
    pub async fn user(&self, role: &str, manager: Option<Uuid>) -> (Uuid, String) {
        let u = format!("u{}", Uuid::new_v4().simple());
        let (id,): (Uuid,) = sqlx::query_as(
            "INSERT INTO users (username, pw_hash, name, role, manager_id) VALUES ($1,$2,$1,$3,$4) RETURNING id",
        )
        .bind(&u).bind(hash_password("pw")).bind(role).bind(manager)
        .fetch_one(&self.db).await.unwrap();
        (id, u)
    }

    pub async fn login(&self, username: &str) -> String {
        let r = self.send(Method::POST, "/api/login", None, Some(json!({"username": username, "password": "pw"}))).await;
        assert_eq!(r.0, StatusCode::OK);
        r.2.expect("cookie")
    }

    /// คืน (status, body json, set-cookie sid)
    pub async fn send(&self, m: Method, uri: &str, cookie: Option<&str>, body: Option<Value>) -> (StatusCode, Value, Option<String>) {
        let mut b = Request::builder().method(m).uri(uri);
        if let Some(c) = cookie { b = b.header(header::COOKIE, c); }
        let req = match body {
            Some(v) => b.header(header::CONTENT_TYPE, "application/json").body(Body::from(v.to_string())),
            None => b.body(Body::empty()),
        }.unwrap();
        self.finish(req).await
    }

    pub async fn finish(&self, req: Request<Body>) -> (StatusCode, Value, Option<String>) {
        let resp = self.app.clone().oneshot(req).await.unwrap();
        let st = resp.status();
        let ck = resp.headers().get(header::SET_COOKIE).and_then(|v| v.to_str().ok()).and_then(|s| s.split(';').next()).map(String::from);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null), ck)
    }
}

#[tokio::test]
async fn login_logout_flow() {
    let t = setup().await;
    let (_, u) = t.user("employee", None).await;
    let bad = t.send(Method::POST, "/api/login", None, Some(json!({"username": u, "password": "nope"}))).await;
    assert_eq!(bad.0, StatusCode::UNAUTHORIZED);
    assert_eq!(t.send(Method::GET, "/api/me", None, None).await.0, StatusCode::UNAUTHORIZED);
    let c = t.login(&u).await;
    let me = t.send(Method::GET, "/api/me", Some(&c), None).await;
    assert_eq!(me.0, StatusCode::OK);
    assert_eq!(me.1["role"], "employee");
    t.send(Method::POST, "/api/logout", Some(&c), None).await;
    assert_eq!(t.send(Method::GET, "/api/me", Some(&c), None).await.0, StatusCode::UNAUTHORIZED);
}

// ---------- items ----------
pub fn multipart(fields: &[(&str, &str)], files: &[(&str, &[u8])]) -> (String, Vec<u8>) {
    let b = "XBOUNDARYX";
    let mut out = vec![];
    for (k, v) in fields {
        out.extend(format!("--{b}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").as_bytes());
    }
    for (name, data) in files {
        out.extend(format!("--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/pdf\r\n\r\n").as_bytes());
        out.extend(*data);
        out.extend(b"\r\n");
    }
    out.extend(format!("--{b}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={b}"), out)
}

impl T {
    pub async fn upload(&self, m: Method, uri: &str, cookie: &str, title: &str, files: &[(&str, &[u8])]) -> (StatusCode, Value, Option<String>) {
        let (ct, body) = multipart(&[("title", title), ("started", "2026-01-05"), ("description", "d")], files);
        let req = Request::builder().method(m).uri(uri).header(header::COOKIE, cookie).header(header::CONTENT_TYPE, ct).body(Body::from(body)).unwrap();
        self.finish(req).await
    }
    /// สร้างรายการพร้อม PDF คืน (item_id, file_id)
    pub async fn item_with_pdf(&self, cookie: &str) -> (Uuid, Uuid) {
        let r = self.upload(Method::POST, "/api/items", cookie, "งาน", &[("r.pdf", b"%PDF-1.4 x")]).await;
        assert_eq!(r.0, StatusCode::CREATED);
        let id: Uuid = r.1["id"].as_str().unwrap().parse().unwrap();
        let (f,): (Uuid,) = sqlx::query_as("SELECT id FROM files WHERE item_id = $1").bind(id).fetch_one(&self.db).await.unwrap();
        (id, f)
    }
}

#[tokio::test]
async fn pdf_upload_validation() {
    let t = setup().await;
    let (_, u) = t.user("employee", None).await;
    let c = t.login(&u).await;
    assert_eq!(t.upload(Method::POST, "/api/items", &c, "x", &[("a.pdf", b"not a pdf")]).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(t.upload(Method::POST, "/api/items", &c, "x", &[("a.txt", b"%PDF-1.4")]).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(t.upload(Method::POST, "/api/items", &c, "", &[]).await.0, StatusCode::BAD_REQUEST);
    t.item_with_pdf(&c).await;
    let list = t.send(Method::GET, "/api/items", Some(&c), None).await;
    assert_eq!(list.1.as_array().unwrap().len(), 1);
    assert_eq!(list.1[0]["files"][0]["orig_name"], "r.pdf");
}

#[tokio::test]
async fn file_download_permissions() {
    let t = setup().await;
    let (boss, bu) = t.user("employee", None).await;
    let (_, eu) = t.user("employee", Some(boss)).await;
    let (_, other) = t.user("employee", None).await;
    let (_, hr) = t.user("hr", None).await;
    let (item, file) = t.item_with_pdf(&t.login(&eu).await).await;
    let uri = format!("/api/file/{file}");
    let get = |c: String| { let t = &t; let uri = uri.clone(); async move { t.send(Method::GET, &uri, Some(&c), None).await.0 } };
    assert_eq!(get(t.login(&eu).await).await, StatusCode::OK);
    assert_eq!(get(t.login(&bu).await).await, StatusCode::OK);
    assert_eq!(get(t.login(&other).await).await, StatusCode::NOT_FOUND);
    assert_eq!(get(t.login(&hr).await).await, StatusCode::NOT_FOUND); // pending
    sqlx::query("UPDATE items SET status='confirmed' WHERE id=$1").bind(item).execute(&t.db).await.unwrap();
    assert_eq!(get(t.login(&hr).await).await, StatusCode::OK);
    assert_eq!(t.send(Method::GET, &uri, None, None).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn confirmed_item_is_locked_and_foreign_item_not_editable() {
    let t = setup().await;
    let (_, a) = t.user("employee", None).await;
    let (_, b) = t.user("employee", None).await;
    let (ca, cb) = (t.login(&a).await, t.login(&b).await);
    let (item, _) = t.item_with_pdf(&ca).await;
    let uri = format!("/api/items/{item}");
    assert_eq!(t.upload(Method::PUT, &uri, &cb, "hack", &[]).await.0, StatusCode::NOT_FOUND);
    assert_eq!(t.upload(Method::PUT, &uri, &ca, "ok", &[]).await.0, StatusCode::NO_CONTENT);
    sqlx::query("UPDATE items SET status='confirmed' WHERE id=$1").bind(item).execute(&t.db).await.unwrap();
    assert_eq!(t.upload(Method::PUT, &uri, &ca, "late", &[]).await.0, StatusCode::CONFLICT);
}

// ---------- review ----------
#[tokio::test]
async fn review_state_machine() {
    let t = setup().await;
    let (boss, bu) = t.user("employee", None).await;
    let (_, eu) = t.user("employee", Some(boss)).await;
    let (_, other_boss) = t.user("employee", None).await;
    let (cb, ce, co) = (t.login(&bu).await, t.login(&eu).await, t.login(&other_boss).await);
    let (item, _) = t.item_with_pdf(&ce).await;
    let post = |c: &str, path: String, body: Option<Value>| { let (t, c) = (&t, c.to_string()); async move { t.send(Method::POST, &path, Some(&c), body).await.0 } };

    // คิวของหัวหน้าเห็น, ของหัวหน้าคนอื่นไม่เห็น
    assert_eq!(t.send(Method::GET, "/api/review", Some(&cb), None).await.1.as_array().unwrap().len(), 1);
    assert_eq!(t.send(Method::GET, "/api/review", Some(&co), None).await.1.as_array().unwrap().len(), 0);
    assert_eq!(t.send(Method::GET, "/api/review", Some(&cb), None).await.1[0]["owner_name"], eu);
    // หัวหน้าผิดคน / เจ้าตัวเอง ยืนยันไม่ได้
    assert_eq!(post(&co, format!("/api/items/{item}/confirm"), None).await, StatusCode::NOT_FOUND);
    assert_eq!(post(&ce, format!("/api/items/{item}/confirm"), None).await, StatusCode::NOT_FOUND);
    // ปฏิเสธต้องมีเหตุผล
    assert_eq!(post(&cb, format!("/api/items/{item}/reject"), Some(json!({"reason": "  "}))).await, StatusCode::BAD_REQUEST);
    assert_eq!(post(&cb, format!("/api/items/{item}/reject"), Some(json!({"reason": "ขาดตัวเลข"}))).await, StatusCode::NO_CONTENT);
    // พนักงานเห็นเหตุผล
    let mine = t.send(Method::GET, "/api/items", Some(&ce), None).await.1;
    assert_eq!(mine[0]["status"], "rejected");
    assert_eq!(mine[0]["reject_reason"], "ขาดตัวเลข");
    // rejected ยืนยันตรงๆ ไม่ได้ ต้องแก้แล้วส่งใหม่
    assert_eq!(post(&cb, format!("/api/items/{item}/confirm"), None).await, StatusCode::CONFLICT);
    assert_eq!(t.upload(Method::PUT, &format!("/api/items/{item}"), &ce, "แก้แล้ว", &[]).await.0, StatusCode::NO_CONTENT);
    let mine = t.send(Method::GET, "/api/items", Some(&ce), None).await.1;
    assert_eq!(mine[0]["status"], "pending");
    assert!(mine[0]["reject_reason"].is_null());
    // ยืนยัน แล้วล็อก
    assert_eq!(post(&cb, format!("/api/items/{item}/confirm"), None).await, StatusCode::NO_CONTENT);
    assert_eq!(post(&cb, format!("/api/items/{item}/confirm"), None).await, StatusCode::CONFLICT);
    assert_eq!(t.upload(Method::PUT, &format!("/api/items/{item}"), &ce, "x", &[]).await.0, StatusCode::CONFLICT);
}

// ---------- portfolio ----------
#[tokio::test]
async fn portfolio_visibility_and_summaries() {
    let t = setup().await;
    let (boss, bu) = t.user("employee", None).await;
    let (emp, eu) = t.user("employee", Some(boss)).await;
    let (_, other) = t.user("employee", None).await;
    let (_, hru) = t.user("hr", None).await;
    let (cb, ce, co, ch) = (t.login(&bu).await, t.login(&eu).await, t.login(&other).await, t.login(&hru).await);
    let (done, _) = t.item_with_pdf(&ce).await;
    let (pending, _) = t.item_with_pdf(&ce).await;
    sqlx::query("UPDATE items SET status='confirmed' WHERE id=$1").bind(done).execute(&t.db).await.unwrap();
    let uri = format!("/api/portfolio/{emp}");
    let get = |c: &str| { let (t, c, u) = (&t, c.to_string(), uri.clone()); async move { t.send(Method::GET, &u, Some(&c), None).await } };

    // สิทธิ์ดู: เจ้าตัว/หัวหน้า/HR ได้ คนอื่นไม่ได้
    for c in [&ce, &cb, &ch] { assert_eq!(get(c).await.0, StatusCode::OK); }
    assert_eq!(get(&co).await.0, StatusCode::NOT_FOUND);
    // พอร์ตมีเฉพาะ confirmed
    let p = get(&cb).await.1;
    assert_eq!(p["items"].as_array().unwrap().len(), 1);
    assert_eq!(p["items"][0]["id"], done.to_string());
    // ไม่มีฟิลด์คะแนน/อันดับใดๆ
    let dump = p.to_string().to_lowercase();
    for w in ["score", "rank", "rating", "grade"] { assert!(!dump.contains(w), "found {w}"); }

    // เขียนสรุป: ต้องอ้างอิง confirmed item ของคนนั้น
    let sum = |c: &str, v: Value| { let (t, c, u) = (&t, c.to_string(), format!("{uri}/summary")); async move { t.send(Method::POST, &u, Some(&c), Some(v)).await.0 } };
    assert_eq!(sum(&cb, json!({"body": "ดี", "item_ids": []})).await, StatusCode::BAD_REQUEST);
    assert_eq!(sum(&cb, json!({"body": "ดี", "item_ids": [pending]})).await, StatusCode::BAD_REQUEST);
    assert_eq!(sum(&cb, json!({"body": "  ", "item_ids": [done]})).await, StatusCode::BAD_REQUEST);
    assert_eq!(sum(&co, json!({"body": "x", "item_ids": [done]})).await, StatusCode::NOT_FOUND);
    assert_eq!(sum(&ce, json!({"body": "ชมตัวเอง", "item_ids": [done]})).await, StatusCode::NOT_FOUND);
    assert_eq!(sum(&cb, json!({"body": "ส่งมอบตรงเวลา", "item_ids": [done]})).await, StatusCode::CREATED);
    assert_eq!(sum(&ch, json!({"body": "ผลงานชัดเจน", "item_ids": [done]})).await, StatusCode::CREATED);
    let p = get(&ch).await.1;
    let kinds: Vec<_> = p["summaries"].as_array().unwrap().iter().map(|s| s["author_kind"].as_str().unwrap().to_string()).collect();
    assert_eq!(kinds, ["manager", "hr"]);
    assert_eq!(p["summaries"][0]["item_ids"][0], done.to_string());
    assert!(get(&ce).await.1["summaries"].as_array().unwrap().is_empty()); // เจ้าตัวไม่เห็นสรุป

    // people
    assert_eq!(t.send(Method::GET, "/api/people", Some(&co), None).await.0, StatusCode::FORBIDDEN);
    assert_eq!(t.send(Method::GET, "/api/people", Some(&cb), None).await.1.as_array().unwrap().len(), 1);
    assert!(t.send(Method::GET, "/api/people", Some(&ch), None).await.1.as_array().unwrap().len() >= 4);
}

#[tokio::test]
async fn hr_cannot_log_work() {
    let t = setup().await;
    let (_, hu) = t.user("hr", None).await;
    let c = t.login(&hu).await;
    assert_eq!(t.upload(Method::POST, "/api/items", &c, "x", &[]).await.0, StatusCode::FORBIDDEN);
}
