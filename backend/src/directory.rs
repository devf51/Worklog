use crate::{auth::{password::hash_blocking, session::revoke_all_sessions}, error::AppError, model::Role};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

const PW_CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";

pub fn temp_password() -> String {
    let mut rng = rand::rng();
    (0..16).map(|_| PW_CHARS[rng.random_range(0..PW_CHARS.len())] as char).collect()
}

pub struct NewUser {
    pub email: String,
    pub name: String,
    pub role: Role,
    pub department_id: Option<Uuid>,
    pub manager_id: Option<Uuid>,
}

/// Outer `None` = leave unchanged; `Some(None)` = clear.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserPatch {
    pub email: Option<String>,
    pub name: Option<String>,
    pub role: Option<Role>,
    #[serde(default, deserialize_with = "double_option")]
    pub department_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "double_option")]
    pub manager_id: Option<Option<Uuid>>,
}

impl UserPatch {
    pub fn is_empty(&self) -> bool {
        self.email.is_none() && self.name.is_none() && self.role.is_none() && self.department_id.is_none() && self.manager_id.is_none()
    }
}

fn double_option<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<Uuid>>, D::Error> {
    Option::<Uuid>::deserialize(d).map(Some)
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct UserRow {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    pub role: String,
    pub department_id: Option<Uuid>,
    pub department_name: Option<String>,
    pub manager_id: Option<Uuid>,
    pub manager_name: Option<String>,
    pub active: bool,
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct DepartmentRow {
    pub id: Uuid,
    pub name: String,
    pub member_count: i64,
}

const USER_SELECT: &str = "SELECT u.id, u.email, u.name, u.role, u.department_id, d.name AS department_name, \
     u.manager_id, m.name AS manager_name, u.active \
     FROM users u LEFT JOIN departments d ON d.id = u.department_id LEFT JOIN users m ON m.id = u.manager_id";

/// Maps unique/foreign-key violations to the domain errors; `unique` is used for 23505.
fn map_db(e: sqlx::Error, unique: AppError) -> AppError {
    match e.as_database_error().and_then(|d| d.code()).as_deref() {
        Some("23505") => unique,
        Some("23503") => AppError::Invalid("unknown manager or department".into()),
        _ => e.into(),
    }
}

async fn audit(tx: &mut Transaction<'_, Postgres>, actor: Uuid, action: &str, detail: serde_json::Value) -> Result<(), AppError> {
    sqlx::query("INSERT INTO audit_log (actor_id, action, detail) VALUES ($1, $2, $3)")
        .bind(actor)
        .bind(action)
        .bind(detail)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Both limits are also CHECKs in 0004_hardening.sql.
const MAX_NAME_CHARS: usize = 200;
/// Bytes, the same measure login applies.
const MAX_EMAIL_BYTES: usize = 254;

fn clean(s: &str, what: &str, max: usize) -> Result<String, AppError> {
    let s = s.trim();
    if s.is_empty() {
        Err(AppError::Invalid(format!("{what} is empty")))
    } else if s.chars().count() > max {
        Err(AppError::Invalid(format!("{what} is too long")))
    } else {
        Ok(s.into())
    }
}

fn clean_email(s: &str) -> Result<String, AppError> {
    let e = clean(s, "email", MAX_EMAIL_BYTES)?.to_lowercase();
    if e.len() <= MAX_EMAIL_BYTES && e.contains('@') { Ok(e) } else { Err(AppError::Invalid("email".into())) }
}

fn role_str(r: Role) -> &'static str {
    match r { Role::Employee => "employee", Role::Hr => "hr" }
}

pub async fn create_user(pool: &PgPool, actor: Uuid, u: NewUser) -> Result<(Uuid, String), AppError> {
    let (email, name) = (clean_email(&u.email)?, clean(&u.name, "name", MAX_NAME_CHARS)?);
    let (pw, hash) = new_temp_password().await; // before the transaction: Argon2 queues
    let mut tx = pool.begin().await?;
    if u.manager_id.is_some() {
        lock_managers(&mut tx).await?;
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO users (email, name, password_hash, role, department_id, manager_id) \
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(&email)
    .bind(name)
    .bind(hash)
    .bind(role_str(u.role))
    .bind(u.department_id)
    .bind(u.manager_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| map_db(e, AppError::EmailTaken))?;
    audit(&mut tx, actor, "user.create", serde_json::json!({ "userId": id, "email": email })).await?;
    tx.commit().await?;
    Ok((id, pw))
}

/// Serializes every transaction that sets a manager, so the cycle check and the write cannot interleave.
const MANAGER_LOCK_KEY: i64 = 0x574c_4d47;

async fn lock_managers(tx: &mut Transaction<'_, Postgres>) -> Result<(), AppError> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)").bind(MANAGER_LOCK_KEY).execute(&mut **tx).await?;
    Ok(())
}

async fn update_user_tx(tx: &mut Transaction<'_, Postgres>, actor: Uuid, id: Uuid, p: UserPatch) -> Result<(), AppError> {
    if id == actor && p.role == Some(Role::Employee) {
        return Err(AppError::SelfDemote);
    }
    let email = p.email.as_deref().map(clean_email).transpose()?;
    let name = p.name.as_deref().map(|n| clean(n, "name", MAX_NAME_CHARS)).transpose()?;
    if let Some(Some(m)) = p.manager_id {
        lock_managers(tx).await?;
        // Walk up from the new manager; reaching `id` means the chain would loop back.
        let (cycle,): (bool,) = sqlx::query_as(
            "WITH RECURSIVE up AS (SELECT id, manager_id FROM users WHERE id = $1 \
               UNION SELECT u.id, u.manager_id FROM users u JOIN up ON u.id = up.manager_id) \
             SELECT EXISTS (SELECT 1 FROM up WHERE id = $2)",
        )
        .bind(m)
        .bind(id)
        .fetch_one(&mut **tx)
        .await?;
        if cycle {
            return Err(AppError::ManagerCycle);
        }
    }
    let res = sqlx::query(
        "UPDATE users SET email = COALESCE($2, email), name = COALESCE($3, name), role = COALESCE($4, role), \
           department_id = CASE WHEN $5 THEN $6 ELSE department_id END, \
           manager_id = CASE WHEN $7 THEN $8 ELSE manager_id END WHERE id = $1",
    )
    .bind(id)
    .bind(email)
    .bind(name)
    .bind(p.role.map(role_str))
    .bind(p.department_id.is_some())
    .bind(p.department_id.flatten())
    .bind(p.manager_id.is_some())
    .bind(p.manager_id.flatten())
    .execute(&mut **tx)
    .await
    .map_err(|e| map_db(e, AppError::EmailTaken))?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    audit(tx, actor, "user.update", serde_json::json!({ "userId": id })).await
}

async fn set_active_tx(tx: &mut Transaction<'_, Postgres>, actor: Uuid, id: Uuid, active: bool) -> Result<i64, AppError> {
    if id == actor && !active {
        return Err(AppError::SelfDeactivate);
    }
    let res = sqlx::query("UPDATE users SET active = $2 WHERE id = $1").bind(id).bind(active).execute(&mut **tx).await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    let (n,): (i64,) = sqlx::query_as("SELECT count(*) FROM users WHERE manager_id = $1 AND active")
        .bind(id)
        .fetch_one(&mut **tx)
        .await?;
    let action = if active { "user.activate" } else { "user.deactivate" };
    audit(tx, actor, action, serde_json::json!({ "userId": id })).await?;
    Ok(n)
}

async fn new_temp_password() -> (String, String) {
    let pw = temp_password();
    let hash = hash_blocking(pw.clone()).await;
    (pw, hash)
}

async fn reset_password_tx(tx: &mut Transaction<'_, Postgres>, actor: Uuid, id: Uuid, hash: String) -> Result<(), AppError> {
    let res = sqlx::query("UPDATE users SET password_hash = $2, must_change_password = true WHERE id = $1")
        .bind(id)
        .bind(hash)
        .execute(&mut **tx)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    // A reset is also the way out of a login lock (anyone can lock an account by guessing); the change-password counter goes too.
    sqlx::query("DELETE FROM login_failures WHERE email = $2 OR EXISTS (SELECT 1 FROM users u WHERE u.id = $1 AND (email = lower(u.email) OR starts_with(email, lower(u.email) || '|')))")
        .bind(id)
        .bind(format!("pw:{id}"))
        .execute(&mut **tx)
        .await?;
    audit(tx, actor, "user.reset_password", serde_json::json!({ "userId": id })).await
}

#[derive(Default)]
pub struct PatchOutcome {
    pub subordinate_count: Option<i64>,
    pub temp_password: Option<String>,
}

/// All-or-nothing: every change, including ending the sessions, runs in one transaction.
pub async fn patch_user(pool: &PgPool, actor: Uuid, id: Uuid, p: UserPatch, active: Option<bool>, reset: bool) -> Result<PatchOutcome, AppError> {
    let new_password = if reset { Some(new_temp_password().await) } else { None };
    let mut tx = pool.begin().await?;
    let mut out = PatchOutcome::default();
    if !p.is_empty() {
        update_user_tx(&mut tx, actor, id, p).await?;
    }
    if let Some(a) = active {
        out.subordinate_count = Some(set_active_tx(&mut tx, actor, id, a).await?);
    }
    if let Some((pw, hash)) = new_password {
        reset_password_tx(&mut tx, actor, id, hash).await?;
        out.temp_password = Some(pw);
    }
    if active == Some(false) || reset {
        revoke_all_sessions(&mut *tx, id, None).await?;
    }
    tx.commit().await?;
    Ok(out)
}

pub async fn update_user(pool: &PgPool, actor: Uuid, id: Uuid, p: UserPatch) -> Result<(), AppError> {
    patch_user(pool, actor, id, p, None, false).await.map(|_| ())
}

/// Returns the number of active direct subordinates (who lose their reviewer when deactivating).
pub async fn set_active(pool: &PgPool, actor: Uuid, id: Uuid, active: bool) -> Result<i64, AppError> {
    let o = patch_user(pool, actor, id, UserPatch::default(), Some(active), false).await?;
    Ok(o.subordinate_count.unwrap_or(0))
}

pub async fn reset_password(pool: &PgPool, actor: Uuid, id: Uuid) -> Result<String, AppError> {
    let o = patch_user(pool, actor, id, UserPatch::default(), None, true).await?;
    Ok(o.temp_password.unwrap_or_default())
}

pub async fn list_users(pool: &PgPool, include_inactive: bool, department_id: Option<Uuid>, after: Option<Uuid>) -> Result<Vec<UserRow>, AppError> {
    let sql = format!(
        "{USER_SELECT} WHERE ($1 OR u.active) AND ($2::uuid IS NULL OR u.department_id = $2) \
         AND ($3::uuid IS NULL OR (u.name, u.email) > (SELECT name, email FROM users WHERE id = $3)) \
         ORDER BY u.name, u.email LIMIT $4"
    );
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(sql)).bind(include_inactive).bind(department_id).bind(after).bind(crate::PAGE_SIZE).fetch_all(pool).await?)
}

pub async fn list_subordinates(pool: &PgPool, manager_id: Uuid) -> Result<Vec<UserRow>, AppError> {
    let sql = format!("{USER_SELECT} WHERE u.manager_id = $1 ORDER BY u.name, u.email");
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(sql)).bind(manager_id).fetch_all(pool).await?)
}

pub async fn create_department(pool: &PgPool, actor: Uuid, name: &str) -> Result<Uuid, AppError> {
    let name = clean(name, "name", MAX_NAME_CHARS)?;
    let mut tx = pool.begin().await?;
    let (id,): (Uuid,) = sqlx::query_as("INSERT INTO departments (name) VALUES ($1) RETURNING id")
        .bind(&name)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| map_db(e, AppError::DepartmentNameTaken))?;
    audit(&mut tx, actor, "department.create", serde_json::json!({ "departmentId": id, "name": name })).await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn rename_department(pool: &PgPool, actor: Uuid, id: Uuid, name: &str) -> Result<(), AppError> {
    let name = clean(name, "name", MAX_NAME_CHARS)?;
    let mut tx = pool.begin().await?;
    let res = sqlx::query("UPDATE departments SET name = $2 WHERE id = $1")
        .bind(id)
        .bind(&name)
        .execute(&mut *tx)
        .await
        .map_err(|e| map_db(e, AppError::DepartmentNameTaken))?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    audit(&mut tx, actor, "department.rename", serde_json::json!({ "departmentId": id, "name": name })).await?;
    Ok(tx.commit().await?)
}

pub async fn delete_department(pool: &PgPool, actor: Uuid, id: Uuid) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    // FK is ON DELETE RESTRICT, which also covers a member added after any pre-check.
    let res = sqlx::query("DELETE FROM departments WHERE id = $1").bind(id).execute(&mut *tx).await.map_err(|e| {
        match e.as_database_error().and_then(|d| d.code()).as_deref() {
            Some("23001" | "23503") => AppError::DepartmentNotEmpty,
            _ => e.into(),
        }
    })?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    audit(&mut tx, actor, "department.delete", serde_json::json!({ "departmentId": id })).await?;
    Ok(tx.commit().await?)
}

pub async fn list_departments(pool: &PgPool) -> Result<Vec<DepartmentRow>, AppError> {
    Ok(sqlx::query_as(
        "SELECT d.id, d.name, count(u.id) AS member_count FROM departments d \
         LEFT JOIN users u ON u.department_id = d.id GROUP BY d.id ORDER BY d.name",
    )
    .fetch_all(pool)
    .await?)
}
