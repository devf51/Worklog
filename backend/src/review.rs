use crate::items::{attach_files, is_manager_of, ItemOut};
use crate::{err, AppState, Me, R};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use uuid::Uuid;

/// คิว pending ของลูกน้องตรง
pub async fn queue(State(st): State<AppState>, me: Me) -> R<Json<Vec<ItemOut>>> {
    let items = sqlx::query_as(crate::sel_items!(
        "WHERE status = 'pending' AND user_id IN (SELECT id FROM users WHERE manager_id = $1) ORDER BY created_at"
    ))
    .bind(me.id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(attach_files(&st.db, items).await?))
}

/// ตรวจว่าเป็นหัวหน้าตรงของเจ้าของรายการ (ไม่ใช่ → 404 ไม่เปิดเผยว่ามีรายการ)
async fn guard(st: &AppState, me: &Me, item: Uuid) -> R<()> {
    let owner: Option<(Uuid,)> = sqlx::query_as("SELECT user_id FROM items WHERE id = $1").bind(item).fetch_optional(&st.db).await?;
    match owner {
        Some((o,)) if is_manager_of(&st.db, me.id, o).await? => Ok(()),
        _ => err(StatusCode::NOT_FOUND, "not found"),
    }
}

pub async fn confirm(State(st): State<AppState>, me: Me, Path(id): Path<Uuid>) -> R<StatusCode> {
    guard(&st, &me, id).await?;
    let n = sqlx::query("UPDATE items SET status='confirmed', confirmed_at=now() WHERE id=$1 AND status='pending'")
        .bind(id).execute(&st.db).await?.rows_affected();
    if n == 0 { return err(StatusCode::CONFLICT, "item is not pending"); }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Reject {
    reason: String,
}

pub async fn reject(State(st): State<AppState>, me: Me, Path(id): Path<Uuid>, Json(r): Json<Reject>) -> R<StatusCode> {
    guard(&st, &me, id).await?;
    let reason = r.reason.trim();
    if reason.is_empty() { return err(StatusCode::BAD_REQUEST, "reason required"); }
    let n = sqlx::query("UPDATE items SET status='rejected', reject_reason=$2 WHERE id=$1 AND status='pending'")
        .bind(id).bind(reason).execute(&st.db).await?.rows_affected();
    if n == 0 { return err(StatusCode::CONFLICT, "item is not pending"); }
    Ok(StatusCode::NO_CONTENT)
}
