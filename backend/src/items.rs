use crate::{err, AppState, Me, E, R};
use axum::extract::{Multipart, Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Serialize, sqlx::FromRow)]
pub struct ItemOut {
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub started: NaiveDate,
    pub ended: Option<NaiveDate>,
    pub description: String,
    pub status: String,
    pub reject_reason: Option<String>,
    pub confirmed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    #[sqlx(skip)]
    pub files: Vec<FileOut>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct FileOut {
    pub id: Uuid,
    pub item_id: Uuid,
    pub orig_name: String,
}

/// SELECT ของ ItemOut ต่อท้ายด้วย literal (sqlx 0.9 ไม่รับ SQL ที่ประกอบตอนรัน)
#[macro_export]
macro_rules! sel_items {
    ($tail:literal) => {
        concat!("SELECT id, user_id, title, started, ended, description, status, reject_reason, confirmed_at, created_at FROM items ", $tail)
    };
}

pub async fn attach_files(db: &PgPool, mut items: Vec<ItemOut>) -> R<Vec<ItemOut>> {
    let ids: Vec<Uuid> = items.iter().map(|i| i.id).collect();
    let files: Vec<FileOut> = sqlx::query_as("SELECT id, item_id, orig_name FROM files WHERE item_id = ANY($1) ORDER BY orig_name")
        .bind(&ids)
        .fetch_all(db)
        .await?;
    for f in files {
        if let Some(i) = items.iter_mut().find(|i| i.id == f.item_id) {
            i.files.push(f);
        }
    }
    Ok(items)
}

pub async fn is_manager_of(db: &PgPool, manager: Uuid, user: Uuid) -> R<bool> {
    let r: Option<(i32,)> = sqlx::query_as("SELECT 1 FROM users WHERE id = $1 AND manager_id = $2")
        .bind(user).bind(manager).fetch_optional(db).await?;
    Ok(r.is_some())
}

struct Form {
    title: String,
    started: NaiveDate,
    ended: Option<NaiveDate>,
    description: String,
    files: Vec<(String, Vec<u8>)>,
}

fn bad<T>(m: &str) -> R<T> {
    err(StatusCode::BAD_REQUEST, m)
}

async fn parse_form(mut mp: Multipart) -> R<Form> {
    let (mut title, mut started, mut ended, mut description) = (String::new(), None, None, String::new());
    let mut files = vec![];
    while let Some(f) = mp.next_field().await.map_err(|_| E(StatusCode::BAD_REQUEST, "bad multipart".into()))? {
        let name = f.name().unwrap_or("").to_string();
        let fname = f.file_name().map(String::from);
        let data = f.bytes().await.map_err(|_| E(StatusCode::PAYLOAD_TOO_LARGE, "body too large".into()))?;
        let text = || String::from_utf8_lossy(&data).trim().to_string();
        match name.as_str() {
            "title" => title = text(),
            "description" => description = text(),
            "started" => started = NaiveDate::parse_from_str(&text(), "%Y-%m-%d").ok(),
            "ended" if !text().is_empty() => match NaiveDate::parse_from_str(&text(), "%Y-%m-%d") {
                Ok(d) => ended = Some(d),
                Err(_) => return bad("bad ended date"),
            },
            "file" if !data.is_empty() => {
                let fname = fname.unwrap_or_default();
                if !fname.to_lowercase().ends_with(".pdf") || !data.starts_with(b"%PDF-") {
                    return bad("only PDF files are accepted");
                }
                files.push((fname, data.to_vec()));
            }
            _ => {}
        }
    }
    if title.is_empty() { return bad("title required"); }
    let Some(started) = started else { return bad("started date required (YYYY-MM-DD)") };
    if ended.is_some_and(|e| e < started) { return bad("ended before started"); }
    Ok(Form { title, started, ended, description, files })
}

async fn save_files(st: &AppState, tx: &mut sqlx::PgConnection, item: Uuid, files: Vec<(String, Vec<u8>)>) -> R<()> {
    for (orig, data) in files {
        let stored = format!("{}.pdf", Uuid::new_v4());
        // shortcut: ไฟล์ที่เขียนแล้วจะตกค้างถ้า commit ล้มเหลว; ล้างด้วยมือ/cron เมื่อมีปัญหาจริง
        tokio::fs::write(format!("{}/{}", st.upload_dir, stored), data).await
            .map_err(|_| E(StatusCode::INTERNAL_SERVER_ERROR, "cannot store file".into()))?;
        sqlx::query("INSERT INTO files (item_id, stored_name, orig_name) VALUES ($1,$2,$3)")
            .bind(item).bind(stored).bind(orig).execute(&mut *tx).await?;
    }
    Ok(())
}

pub async fn list_mine(State(st): State<AppState>, me: Me) -> R<Json<Vec<ItemOut>>> {
    let items = sqlx::query_as(crate::sel_items!("WHERE user_id = $1 ORDER BY started DESC, created_at DESC"))
        .bind(me.id).fetch_all(&st.db).await?;
    Ok(Json(attach_files(&st.db, items).await?))
}

pub async fn create(State(st): State<AppState>, me: Me, mp: Multipart) -> R<(StatusCode, Json<serde_json::Value>)> {
    if me.role == "hr" { return err(StatusCode::FORBIDDEN, "hr does not log work"); }
    let f = parse_form(mp).await?;
    let mut tx = st.db.begin().await?;
    let (id,): (Uuid,) = sqlx::query_as("INSERT INTO items (user_id, title, started, ended, description) VALUES ($1,$2,$3,$4,$5) RETURNING id")
        .bind(me.id).bind(&f.title).bind(f.started).bind(f.ended).bind(&f.description)
        .fetch_one(&mut *tx).await?;
    save_files(&st, &mut tx, id, f.files).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(serde_json::json!({ "id": id }))))
}

/// แก้รายการของตัวเอง (pending/rejected) แล้วส่งกลับเป็น pending; เพิ่มไฟล์ได้ ลบไฟล์ไม่ได้ (shortcut)
pub async fn update(State(st): State<AppState>, me: Me, Path(id): Path<Uuid>, mp: Multipart) -> R<StatusCode> {
    let f = parse_form(mp).await?;
    let mut tx = st.db.begin().await?;
    let row: Option<(String,)> = sqlx::query_as("SELECT status FROM items WHERE id = $1 AND user_id = $2 FOR UPDATE")
        .bind(id).bind(me.id).fetch_optional(&mut *tx).await?;
    match row {
        None => return err(StatusCode::NOT_FOUND, "not found"),
        Some((s,)) if s == "confirmed" => return err(StatusCode::CONFLICT, "confirmed items are locked"),
        _ => {}
    }
    sqlx::query("UPDATE items SET title=$2, started=$3, ended=$4, description=$5, status='pending', reject_reason=NULL WHERE id=$1")
        .bind(id).bind(&f.title).bind(f.started).bind(f.ended).bind(&f.description)
        .execute(&mut *tx).await?;
    save_files(&st, &mut tx, id, f.files).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// เจ้าของเห็นทุกสถานะ, หัวหน้าตรงเห็นทุกสถานะ (ต้องเห็น pending เพื่อยืนยัน), HR เห็นเฉพาะ confirmed
pub async fn download(State(st): State<AppState>, me: Me, Path(id): Path<Uuid>) -> R<Response> {
    let row: Option<(String, Uuid, String)> = sqlx::query_as(
        "SELECT f.stored_name, i.user_id, i.status FROM files f JOIN items i ON i.id = f.item_id WHERE f.id = $1")
        .bind(id).fetch_optional(&st.db).await?;
    let Some((stored, owner, status)) = row else { return err(StatusCode::NOT_FOUND, "not found") };
    let ok = owner == me.id
        || is_manager_of(&st.db, me.id, owner).await?
        || (me.role == "hr" && status == "confirmed");
    if !ok {
        return err(StatusCode::NOT_FOUND, "not found"); // 404 ไม่เปิดเผยว่าไฟล์มีอยู่
    }
    let data = tokio::fs::read(format!("{}/{}", st.upload_dir, stored)).await
        .map_err(|_| E(StatusCode::NOT_FOUND, "file missing".into()))?;
    Ok((
        [(header::CONTENT_TYPE, "application/pdf"), (header::CONTENT_DISPOSITION, "inline; filename=\"evidence.pdf\""), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")],
        data,
    ).into_response())
}
