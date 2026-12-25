//! HR people list: only pending and rejected-not-resubmitted counts (no confirmed counts, never ordered by outcome).
use crate::{access::{can, Action, Target}, error::AppError, model::Actor};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct PersonRow {
    pub id: Uuid,
    pub name: String,
    pub department_name: Option<String>,
    pub manager_name: Option<String>,
    pub pending_count: i64,
    pub pending_oldest_days: Option<i64>,
    pub rejected_count: i64,
    pub rejected_oldest_days: Option<i64>,
    pub active: bool,
}

/// Calendar days (Asia/Bangkok) from `ts` to now.
macro_rules! days {
    ($ts:literal) => {
        concat!("((now() AT TIME ZONE 'Asia/Bangkok')::date - (", $ts, " AT TIME ZONE 'Asia/Bangkok')::date)")
    };
}

pub async fn list_people(
    pool: &PgPool,
    actor: &Actor,
    department_id: Option<Uuid>,
    include_inactive: bool,
    name_query: Option<&str>,
    after: Option<Uuid>,
) -> Result<Vec<PersonRow>, AppError> {
    if !can(actor, Action::HrView, &Target::default()) {
        return Err(AppError::NotFound);
    }
    let pattern = name_query.filter(|q| !q.is_empty()).map(|q| format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")));
    // latest version per report = highest version_no; only that version's status counts.
    let sql = concat!(
        "SELECT u.id, u.name, d.name AS department_name, m.name AS manager_name, u.active, \
         count(*) FILTER (WHERE l.status = 'pending') AS pending_count, \
         max(", days!("l.uploaded_at"), ") FILTER (WHERE l.status = 'pending')::bigint AS pending_oldest_days, \
         count(*) FILTER (WHERE l.status = 'rejected') AS rejected_count, \
         max(", days!("l.reviewed_at"), ") FILTER (WHERE l.status = 'rejected')::bigint AS rejected_oldest_days \
         FROM users u LEFT JOIN departments d ON d.id = u.department_id LEFT JOIN users m ON m.id = u.manager_id \
         LEFT JOIN reports r ON r.owner_id = u.id \
         LEFT JOIN LATERAL (SELECT v.status, v.uploaded_at, v.reviewed_at FROM report_versions v \
            WHERE v.report_id = r.id ORDER BY v.version_no DESC LIMIT 1) l ON true \
         WHERE ($1::uuid IS NULL OR u.department_id = $1) AND ($2 OR u.active) \
           AND ($3::text IS NULL OR u.name ILIKE $3 ESCAPE '\\') \
           AND ($4::uuid IS NULL OR (u.name, u.id) > (SELECT name, id FROM users WHERE id = $4)) \
         GROUP BY u.id, d.name, m.name ORDER BY u.name, u.id LIMIT $5"
    );
    Ok(sqlx::query_as(sql).bind(department_id).bind(include_inactive).bind(pattern).bind(after).bind(crate::PAGE_SIZE).fetch_all(pool).await?)
}
