//! Reports and their versions. Every function checks `can` itself; no permission => `NotFound`.
use crate::{
    access::{can, Action, Target},
    error::AppError,
    model::{Actor, VersionStatus},
    pdf::check_pdf,
};
use serde::Serialize;
use sqlx::{PgConnection, PgPool};

/// Per owner, counting every stored version (versions are never deleted).
pub const MAX_VERSIONS_PER_OWNER: usize = 100;
pub const MAX_BYTES_PER_OWNER: usize = 100 * 1024 * 1024;
const MAX_COMMENT_CHARS: usize = 2000;
/// Longer names make the download header too big for clients; also a CHECK in 0004_hardening.sql.
const MAX_FILE_NAME_CHARS: usize = 255;
use uuid::Uuid;

/// Version columns without file_bytes; `$tail` continues the SELECT (must join `v` and `rv`).
macro_rules! vsel {
    ($tail:literal) => {
        concat!(
            "SELECT v.id, v.version_no, v.file_name, v.status, ",
            "to_char(v.uploaded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS uploaded_at, ",
            "to_char(v.reviewed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS reviewed_at, ",
            "v.review_comment, rv.name AS reviewer_name",
            $tail
        )
    };
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct VersionRow {
    pub id: Uuid,
    pub version_no: i32,
    pub file_name: String,
    pub status: VersionStatus,
    pub uploaded_at: String,
    pub reviewed_at: Option<String>,
    pub review_comment: Option<String>,
    pub reviewer_name: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportRow {
    pub report_id: Uuid,
    pub latest: VersionRow,
    pub latest_confirmed: Option<VersionRow>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct PendingRow {
    pub version_id: Uuid,
    pub report_id: Uuid,
    pub owner_id: Uuid,
    pub owner_name: String,
    pub version_no: i32,
    pub file_name: String,
    pub uploaded_at: String,
    pub previous_rejection: Option<String>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct TeamMember {
    pub id: Uuid,
    pub name: String,
    pub pending_count: i64,
}

#[derive(sqlx::FromRow)]
struct Flat {
    report_id: Uuid,
    #[sqlx(flatten)]
    v: VersionRow,
}

async fn audit(c: &mut PgConnection, actor: &Actor, action: &str, version_id: Uuid, detail: Option<serde_json::Value>) -> Result<(), AppError> {
    sqlx::query("INSERT INTO audit_log (actor_id, action, version_id, detail) VALUES ($1, $2, $3, $4)")
        .bind(actor.id)
        .bind(action)
        .bind(version_id)
        .bind(detail)
        .execute(c)
        .await?;
    Ok(())
}

/// Refuses a new version that would pass the owner's quota. The advisory lock makes concurrent uploads by one owner count one by one.
async fn check_quota(c: &mut PgConnection, owner: Uuid, incoming: usize) -> Result<(), AppError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text, 0))").bind(owner).execute(&mut *c).await?;
    let (n, bytes): (i64, i64) = sqlx::query_as(
        "SELECT count(*), COALESCE(sum(octet_length(v.file_bytes)), 0)::bigint FROM report_versions v \
         JOIN reports r ON r.id = v.report_id WHERE r.owner_id = $1",
    )
    .bind(owner)
    .fetch_one(&mut *c)
    .await?;
    let (n, bytes) = (usize::try_from(n).unwrap_or(usize::MAX), usize::try_from(bytes).unwrap_or(usize::MAX));
    if n >= MAX_VERSIONS_PER_OWNER || bytes.saturating_add(incoming) > MAX_BYTES_PER_OWNER {
        return Err(AppError::QuotaExceeded);
    }
    Ok(())
}

async fn insert_version(c: &mut PgConnection, report_id: Uuid, no: i32, name: &str, bytes: &[u8]) -> Result<Uuid, AppError> {
    let sha = crate::hash::sha256_hex(bytes);
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO report_versions (report_id, version_no, file_name, file_bytes, sha256, status) \
         VALUES ($1, $2, $3, $4, $5, 'pending') RETURNING id",
    )
    .bind(report_id)
    .bind(no)
    .bind(name)
    .bind(bytes)
    .bind(sha)
    .fetch_one(c)
    .await?;
    Ok(id)
}

fn check_file(name: &str, bytes: &[u8]) -> Result<(), AppError> {
    if name.chars().count() > MAX_FILE_NAME_CHARS {
        return Err(AppError::NameTooLong);
    }
    check_pdf(bytes)
}

pub async fn upload(pool: &PgPool, actor: &Actor, file_name: &str, bytes: &[u8]) -> Result<(Uuid, Uuid), AppError> {
    if !can(actor, Action::ReportCreate, &Target::default()) {
        return Err(AppError::NotFound);
    }
    check_file(file_name, bytes)?;
    let mut tx = pool.begin().await?;
    check_quota(&mut tx, actor.id, bytes.len()).await?;
    let (report,): (Uuid,) = sqlx::query_as("INSERT INTO reports (owner_id) VALUES ($1) RETURNING id")
        .bind(actor.id)
        .fetch_one(&mut *tx)
        .await?;
    let version = insert_version(&mut tx, report, 1, file_name, bytes).await?;
    audit(&mut tx, actor, "upload", version, Some(serde_json::json!({ "reportId": report, "versionNo": 1 }))).await?;
    tx.commit().await?;
    Ok((report, version))
}

pub async fn add_version(pool: &PgPool, actor: &Actor, report_id: Uuid, file_name: &str, bytes: &[u8]) -> Result<Uuid, AppError> {
    let mut tx = pool.begin().await?;
    let owner: Option<Uuid> = sqlx::query_scalar("SELECT owner_id FROM reports WHERE id = $1 FOR UPDATE")
        .bind(report_id)
        .fetch_optional(&mut *tx)
        .await?;
    let target = Target { owner_id: owner, ..Default::default() };
    if owner.is_none() || !can(actor, Action::VersionAdd, &target) {
        return Err(AppError::NotFound);
    }
    check_file(file_name, bytes)?;
    check_quota(&mut tx, actor.id, bytes.len()).await?;
    let old: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE report_versions SET status = 'withdrawn' WHERE report_id = $1 AND status = 'pending' RETURNING id",
    )
    .bind(report_id)
    .fetch_all(&mut *tx)
    .await?;
    for id in old {
        audit(&mut tx, actor, "withdraw", id, Some(serde_json::json!({ "reason": "superseded" }))).await?;
    }
    let no: i32 = sqlx::query_scalar("SELECT COALESCE(MAX(version_no), 0) + 1 FROM report_versions WHERE report_id = $1")
        .bind(report_id)
        .fetch_one(&mut *tx)
        .await?;
    let version = insert_version(&mut tx, report_id, no, file_name, bytes).await?;
    audit(&mut tx, actor, "add_version", version, Some(serde_json::json!({ "reportId": report_id, "versionNo": no }))).await?;
    tx.commit().await?;
    Ok(version)
}

/// Owner, owner's CURRENT manager and the version status, read fresh from the DB. With `lock` the owner row is
/// share-locked until the caller's transaction ends, so HR cannot change the manager between this check and the write.
async fn version_target(c: &mut PgConnection, version_id: Uuid, lock: bool) -> Result<Target, AppError> {
    let sql = format!(
        "SELECT r.owner_id, o.manager_id, v.status FROM report_versions v \
         JOIN reports r ON r.id = v.report_id JOIN users o ON o.id = r.owner_id WHERE v.id = $1{}",
        if lock { " FOR SHARE OF o" } else { "" }
    );
    let row: Option<(Uuid, Option<Uuid>, VersionStatus)> = sqlx::query_as(sqlx::AssertSqlSafe(sql)) // sql built only from constants above
        .bind(version_id)
        .fetch_optional(c)
        .await?;
    let (owner, manager, status) = row.ok_or(AppError::NotFound)?;
    Ok(Target { owner_id: Some(owner), owner_manager_id: manager, status: Some(status), member_manager_id: None })
}

enum Decision<'a> {
    Withdraw,
    Confirm,
    Reject(&'a str),
}

/// Shared by withdraw/confirm/reject: permission check, then an atomic pending -> new status update.
async fn transition(pool: &PgPool, actor: &Actor, version_id: Uuid, decision: Decision<'_>) -> Result<(), AppError> {
    let (action, status, audit_name, comment) = match decision {
        Decision::Withdraw => (Action::VersionWithdraw, "withdrawn", "withdraw", None),
        Decision::Confirm => (Action::VersionReview, "confirmed", "confirm", None),
        Decision::Reject(c) => (Action::VersionReview, "rejected", "reject", Some(c)),
    };
    let mut tx = pool.begin().await?;
    let mut target = version_target(&mut tx, version_id, true).await?;
    if action == Action::VersionReview {
        target.status = Some(VersionStatus::Pending); // pendingness is enforced atomically by the UPDATE (-> 409, not 404)
    }
    if !can(actor, action, &target) {
        return Err(AppError::NotFound);
    }
    if let Some(c) = comment {
        match c.chars().count() {
            n if n < 10 => return Err(AppError::CommentTooShort),
            n if n > MAX_COMMENT_CHARS => return Err(AppError::CommentTooLong),
            _ => {}
        }
    }
    let reviewer = (action == Action::VersionReview).then_some(actor.id);
    let n = sqlx::query(
        "UPDATE report_versions SET status = $2, reviewed_by = $3, \
         reviewed_at = CASE WHEN $3::uuid IS NULL THEN NULL ELSE now() END, review_comment = $4 \
         WHERE id = $1 AND status = 'pending'",
    )
    .bind(version_id)
    .bind(status)
    .bind(reviewer)
    .bind(comment)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(AppError::NotPending);
    }
    audit(&mut tx, actor, audit_name, version_id, None).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn withdraw(pool: &PgPool, actor: &Actor, version_id: Uuid) -> Result<(), AppError> {
    transition(pool, actor, version_id, Decision::Withdraw).await
}

pub async fn confirm(pool: &PgPool, actor: &Actor, version_id: Uuid) -> Result<(), AppError> {
    transition(pool, actor, version_id, Decision::Confirm).await
}

pub async fn reject(pool: &PgPool, actor: &Actor, version_id: Uuid, comment: &str) -> Result<(), AppError> {
    transition(pool, actor, version_id, Decision::Reject(comment.trim())).await
}

/// All of `owner_id`'s reports (HR: only their confirmed versions), newest activity first.
async fn portfolio(pool: &PgPool, owner_id: Uuid, confirmed_only: bool) -> Result<Vec<ReportRow>, AppError> {
    let flat: Vec<Flat> = sqlx::query_as(vsel!(
        ", v.report_id FROM report_versions v JOIN reports r ON r.id = v.report_id \
         LEFT JOIN users rv ON rv.id = v.reviewed_by \
         WHERE r.owner_id = $1 AND (NOT $2 OR v.status = 'confirmed') ORDER BY v.report_id, v.version_no"
    ))
    .bind(owner_id)
    .bind(confirmed_only)
    .fetch_all(pool)
    .await?;
    let mut rows: Vec<ReportRow> = Vec::new();
    for f in flat {
        let confirmed = (f.v.status == VersionStatus::Confirmed).then(|| f.v.clone());
        match rows.last_mut() {
            Some(r) if r.report_id == f.report_id => {
                r.latest = f.v;
                if confirmed.is_some() {
                    r.latest_confirmed = confirmed;
                }
            }
            _ => rows.push(ReportRow { report_id: f.report_id, latest: f.v, latest_confirmed: confirmed }),
        }
    }
    rows.sort_by(|a, b| b.latest.uploaded_at.cmp(&a.latest.uploaded_at));
    Ok(rows)
}

pub async fn list_mine(pool: &PgPool, actor: &Actor) -> Result<Vec<ReportRow>, AppError> {
    portfolio(pool, actor.id, false).await
}

const PENDING_FROM: &str = "FROM report_versions v JOIN reports r ON r.id = v.report_id \
    JOIN users o ON o.id = r.owner_id WHERE o.manager_id = $1 AND o.active AND v.status = 'pending'";

/// Count shown in the menu; same filter as the queue (active owners only).
pub async fn pending_count(pool: &PgPool, actor: &Actor) -> Result<i64, AppError> {
    let sql = format!("SELECT count(*) {PENDING_FROM}");
    Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).bind(actor.id).fetch_one(pool).await?)
}

/// Oldest first, one page: the rows after the version `after`.
pub async fn list_pending_for(pool: &PgPool, actor: &Actor, after: Option<Uuid>) -> Result<Vec<PendingRow>, AppError> {
    let sql = format!(
        "SELECT v.id AS version_id, v.report_id, o.id AS owner_id, o.name AS owner_name, v.version_no, v.file_name, \
         to_char(v.uploaded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS uploaded_at, \
         (SELECT p.review_comment FROM report_versions p WHERE p.report_id = v.report_id \
            AND p.version_no = v.version_no - 1 AND p.status = 'rejected') AS previous_rejection \
         {PENDING_FROM} AND ($2::uuid IS NULL OR (v.uploaded_at, v.id) > (SELECT uploaded_at, id FROM report_versions WHERE id = $2)) \
         ORDER BY v.uploaded_at, v.id LIMIT $3"
    );
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(sql)).bind(actor.id).bind(after).bind(crate::PAGE_SIZE).fetch_all(pool).await?)
}

pub async fn list_team(pool: &PgPool, actor: &Actor) -> Result<Vec<TeamMember>, AppError> {
    Ok(sqlx::query_as(
        "SELECT u.id, u.name, (SELECT count(*) FROM report_versions v JOIN reports r ON r.id = v.report_id \
           WHERE r.owner_id = u.id AND v.status = 'pending') AS pending_count \
         FROM users u WHERE u.manager_id = $1 AND u.active ORDER BY u.name, u.id",
    )
    .bind(actor.id)
    .fetch_all(pool)
    .await?)
}

async fn manager_of(pool: &PgPool, person_id: Uuid) -> Result<Option<Uuid>, AppError> {
    let m: Option<Option<Uuid>> = sqlx::query_scalar("SELECT manager_id FROM users WHERE id = $1")
        .bind(person_id)
        .fetch_optional(pool)
        .await?;
    m.ok_or(AppError::NotFound)
}

/// Direct manager only: every status of a team member's reports.
pub async fn list_team_member_reports(pool: &PgPool, actor: &Actor, person_id: Uuid) -> Result<Vec<ReportRow>, AppError> {
    let manager = manager_of(pool, person_id).await?;
    if !can(actor, Action::TeamView, &Target { member_manager_id: manager, ..Default::default() }) {
        return Err(AppError::NotFound);
    }
    portfolio(pool, person_id, false).await
}

/// HR view (used by the /api/hr/people routes): only confirmed versions, latest confirmed per report.
pub async fn list_confirmed_reports_of(pool: &PgPool, actor: &Actor, person_id: Uuid) -> Result<Vec<ReportRow>, AppError> {
    manager_of(pool, person_id).await?;
    if !can(actor, Action::HrView, &Target::default()) {
        return Err(AppError::NotFound);
    }
    portfolio(pool, person_id, true).await
}

/// Newest first; only versions the actor may read. None visible => NotFound.
pub async fn versions_of(pool: &PgPool, actor: &Actor, report_id: Uuid) -> Result<Vec<VersionRow>, AppError> {
    let rows: Vec<(Uuid, Option<Uuid>, VersionRow)> = sqlx::query_as::<_, OwnedVersion>(vsel!(
        ", r.owner_id, o.manager_id AS owner_manager_id FROM report_versions v JOIN reports r ON r.id = v.report_id \
         JOIN users o ON o.id = r.owner_id LEFT JOIN users rv ON rv.id = v.reviewed_by \
         WHERE v.report_id = $1 ORDER BY v.version_no DESC"
    ))
    .bind(report_id)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|o| (o.owner_id, o.owner_manager_id, o.v))
    .collect();
    let visible: Vec<VersionRow> = rows
        .into_iter()
        .filter(|(owner, mgr, v)| {
            let t = Target { owner_id: Some(*owner), owner_manager_id: *mgr, status: Some(v.status), member_manager_id: None };
            can(actor, Action::VersionRead, &t)
        })
        .map(|(_, _, v)| v)
        .collect();
    if visible.is_empty() { Err(AppError::NotFound) } else { Ok(visible) }
}

#[derive(sqlx::FromRow)]
struct OwnedVersion {
    owner_id: Uuid,
    owner_manager_id: Option<Uuid>,
    #[sqlx(flatten)]
    v: VersionRow,
}

/// One download chunk: the most of a file held in memory per request.
pub const FILE_CHUNK: i32 = 1 << 20;

/// Checks the permission and returns the file's name and size; read the content with `file_chunk`.
pub async fn get_file(pool: &PgPool, actor: &Actor, version_id: Uuid) -> Result<(String, i64), AppError> {
    let mut tx = pool.begin().await?;
    let target = version_target(&mut tx, version_id, true).await?;
    if !can(actor, Action::VersionRead, &target) {
        return Err(AppError::NotFound);
    }
    Ok(sqlx::query_as("SELECT file_name, octet_length(file_bytes)::bigint FROM report_versions WHERE id = $1")
        .bind(version_id)
        .fetch_one(&mut *tx)
        .await?)
}

/// Up to `FILE_CHUNK` bytes from `offset`. Call only after `get_file` allowed it. Chunks cannot disagree:
/// a stored file is never changed or deleted (triggers in 0001_init.sql).
pub async fn file_chunk(pool: &PgPool, version_id: Uuid, offset: i64) -> Result<Vec<u8>, AppError> {
    Ok(sqlx::query_scalar("SELECT substring(file_bytes FROM $2 FOR $3) FROM report_versions WHERE id = $1")
        .bind(version_id)
        .bind(i32::try_from(offset + 1).map_err(|_| AppError::NotFound)?) // SQL offsets are 1-based
        .bind(FILE_CHUNK)
        .fetch_one(pool)
        .await?)
}
