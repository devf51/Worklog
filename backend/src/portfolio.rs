use crate::items::{attach_files, is_manager_of, ItemOut};
use crate::{err, AppState, Me, R};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Serialize, sqlx::FromRow)]
struct SummaryOut {
    id: Uuid,
    author_name: String,
    author_kind: String,
    body: String,
    created_at: DateTime<Utc>,
    item_ids: Vec<Uuid>,
}

#[derive(Serialize)]
pub struct Portfolio {
    user: serde_json::Value,
    items: Vec<ItemOut>,
    summaries: Vec<SummaryOut>,
}

/// เจ้าตัว / หัวหน้าตรง / HR; ไม่เข้าเงื่อนไข → 404
async fn can_view(st: &AppState, me: &Me, uid: Uuid) -> R<bool> {
    Ok(me.id == uid || me.role == "hr" || is_manager_of(&st.db, me.id, uid).await?)
}

pub async fn get(State(st): State<AppState>, me: Me, Path(uid): Path<Uuid>) -> R<Json<Portfolio>> {
    if !can_view(&st, &me, uid).await? {
        return err(StatusCode::NOT_FOUND, "not found");
    }
    let user: Option<(String,)> = sqlx::query_as("SELECT name FROM users WHERE id = $1").bind(uid).fetch_optional(&st.db).await?;
    let Some((name,)) = user else { return err(StatusCode::NOT_FOUND, "not found") };
    let items = sqlx::query_as(crate::sel_items!("WHERE user_id = $1 AND status = 'confirmed' ORDER BY started, created_at"))
        .bind(uid).fetch_all(&st.db).await?;
    // สรุปของผู้ประเมิน เจ้าตัวไม่เห็น (สมมติฐาน — เปลี่ยนได้โดยตัดเงื่อนไขนี้)
    let summaries = if me.id == uid { vec![] } else {
        sqlx::query_as(
            "SELECT s.id, a.name AS author_name, s.author_kind, s.body, s.created_at,
                    COALESCE(array_agg(si.item_id) FILTER (WHERE si.item_id IS NOT NULL), '{}') AS item_ids
             FROM summaries s JOIN users a ON a.id = s.author_id
             LEFT JOIN summary_items si ON si.summary_id = s.id
             WHERE s.user_id = $1 GROUP BY s.id, a.name ORDER BY s.created_at",
        ).bind(uid).fetch_all(&st.db).await?
    };
    Ok(Json(Portfolio {
        user: serde_json::json!({ "id": uid, "name": name }),
        items: attach_files(&st.db, items).await?,
        summaries,
    }))
}

#[derive(Deserialize)]
pub struct NewSummary {
    body: String,
    item_ids: Vec<Uuid>,
}

pub async fn add_summary(State(st): State<AppState>, me: Me, Path(uid): Path<Uuid>, Json(n): Json<NewSummary>) -> R<StatusCode> {
    // ผู้ประเมิน = HR หรือหัวหน้าตรง และประเมินตัวเองไม่ได้
    let kind = if me.role == "hr" { "hr" } else { "manager" };
    if me.id == uid || (kind == "manager" && !is_manager_of(&st.db, me.id, uid).await?) {
        return err(StatusCode::NOT_FOUND, "not found");
    }
    let body = n.body.trim();
    if body.is_empty() { return err(StatusCode::BAD_REQUEST, "body required"); }
    let mut ids = n.item_ids.clone();
    ids.sort();
    ids.dedup();
    if ids.is_empty() { return err(StatusCode::BAD_REQUEST, "reference at least one work item"); }
    let (ok,): (i64,) = sqlx::query_as("SELECT count(*) FROM items WHERE id = ANY($1) AND user_id = $2 AND status = 'confirmed'")
        .bind(&ids).bind(uid).fetch_one(&st.db).await?;
    if ok != ids.len() as i64 { return err(StatusCode::BAD_REQUEST, "items must be confirmed items of this person"); }
    let mut tx = st.db.begin().await?;
    let (sid,): (Uuid,) = sqlx::query_as("INSERT INTO summaries (user_id, author_id, author_kind, body) VALUES ($1,$2,$3,$4) RETURNING id")
        .bind(uid).bind(me.id).bind(kind).bind(body).fetch_one(&mut *tx).await?;
    for i in ids {
        sqlx::query("INSERT INTO summary_items VALUES ($1,$2)").bind(sid).bind(i).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::CREATED)
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Person {
    id: Uuid,
    name: String,
    role: String,
}

/// HR เห็นทุกคน; หัวหน้าเห็นลูกน้องตรง; คนอื่น 403
pub async fn people(State(st): State<AppState>, me: Me) -> R<Json<Vec<Person>>> {
    let rows: Vec<Person> = if me.role == "hr" {
        sqlx::query_as("SELECT id, name, role FROM users ORDER BY name").fetch_all(&st.db).await?
    } else {
        sqlx::query_as("SELECT id, name, role FROM users WHERE manager_id = $1 ORDER BY name").bind(me.id).fetch_all(&st.db).await?
    };
    if rows.is_empty() && me.role != "hr" { return err(StatusCode::FORBIDDEN, "not a manager"); }
    Ok(Json(rows))
}
