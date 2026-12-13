use crate::{
    access::{can, Action, Target},
    auth::CurrentUser,
    directory::{self, NewUser, UserPatch},
    error::AppError,
    model::Role,
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, patch},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/hr/users", get(list_users).post(create_user))
        .route("/api/hr/users/{id}", patch(patch_user))
        .route("/api/hr/users/{id}/subordinates", get(subordinates))
        .route("/api/hr/departments", get(list_departments).post(create_department))
        .route("/api/hr/departments/{id}", patch(rename_department).delete(delete_department))
}

/// Non-HR callers get 404 so the routes' existence is not revealed.
fn hr_only(u: &CurrentUser, action: Action) -> Result<(), AppError> {
    if can(&u.actor, action, &Target::default()) { Ok(()) } else { Err(AppError::NotFound) }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListQuery {
    #[serde(default)]
    include_inactive: bool,
    department_id: Option<Uuid>,
}

async fn list_users(State(s): State<AppState>, u: CurrentUser, Query(q): Query<ListQuery>) -> Result<Json<Value>, AppError> {
    hr_only(&u, Action::HrUsersManage)?;
    Ok(Json(json!(directory::list_users(&s.pool, q.include_inactive, q.department_id).await?)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateBody {
    email: String,
    name: String,
    role: Role,
    department_id: Option<Uuid>,
    manager_id: Option<Uuid>,
}

async fn create_user(State(s): State<AppState>, u: CurrentUser, Json(b): Json<CreateBody>) -> Result<(StatusCode, Json<Value>), AppError> {
    hr_only(&u, Action::HrUsersManage)?;
    let nu = NewUser { email: b.email, name: b.name, role: b.role, department_id: b.department_id, manager_id: b.manager_id };
    let (id, pw) = directory::create_user(&s.pool, u.actor.id, nu).await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "tempPassword": pw }))))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PatchBody {
    #[serde(flatten)]
    fields: UserPatch,
    active: Option<bool>,
    #[serde(default)]
    reset_password: bool,
}

async fn patch_user(State(s): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>, Json(b): Json<PatchBody>) -> Result<Json<Value>, AppError> {
    hr_only(&u, Action::HrUsersManage)?;
    let mut out = json!({});
    if !b.fields.is_empty() {
        directory::update_user(&s.pool, u.actor.id, id, b.fields).await?;
    }
    if let Some(active) = b.active {
        out["subordinateCount"] = json!(directory::set_active(&s.pool, u.actor.id, id, active).await?);
    }
    if b.reset_password {
        out["tempPassword"] = json!(directory::reset_password(&s.pool, u.actor.id, id).await?);
    }
    Ok(Json(out))
}

async fn subordinates(State(s): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Value>, AppError> {
    hr_only(&u, Action::HrUsersManage)?;
    Ok(Json(json!(directory::list_subordinates(&s.pool, id).await?)))
}

async fn list_departments(State(s): State<AppState>, u: CurrentUser) -> Result<Json<Value>, AppError> {
    hr_only(&u, Action::HrDepartmentsManage)?;
    Ok(Json(json!(directory::list_departments(&s.pool).await?)))
}

#[derive(Deserialize)]
struct NameBody {
    name: String,
}

async fn create_department(State(s): State<AppState>, u: CurrentUser, Json(b): Json<NameBody>) -> Result<(StatusCode, Json<Value>), AppError> {
    hr_only(&u, Action::HrDepartmentsManage)?;
    let id = directory::create_department(&s.pool, u.actor.id, &b.name).await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "name": b.name.trim(), "memberCount": 0 }))))
}

async fn rename_department(State(s): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>, Json(b): Json<NameBody>) -> Result<StatusCode, AppError> {
    hr_only(&u, Action::HrDepartmentsManage)?;
    directory::rename_department(&s.pool, u.actor.id, id, &b.name).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn delete_department(State(s): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<StatusCode, AppError> {
    hr_only(&u, Action::HrDepartmentsManage)?;
    directory::delete_department(&s.pool, u.actor.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
