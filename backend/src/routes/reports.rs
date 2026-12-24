use crate::{auth::CurrentUser, error::AppError, pdf::content_disposition, reports, state::AppState};
use axum::{
    body::Bytes,
    extract::{multipart::Multipart, Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/reports/mine", get(mine))
        .route("/api/reports", post(create))
        .route("/api/reports/{id}/versions", get(versions).post(add_version))
        .route("/api/versions/{id}/withdraw", post(withdraw))
        .route("/api/versions/{id}/file", get(file))
}

/// Reads the `file` field; an over-limit body surfaces here as a 413 multipart error.
async fn read_file(mut mp: Multipart) -> Result<(String, Bytes), AppError> {
    let bad = |e: axum::extract::multipart::MultipartError| {
        if e.status() == StatusCode::PAYLOAD_TOO_LARGE { AppError::TooLarge } else { AppError::Invalid("multipart".into()) }
    };
    while let Some(field) = mp.next_field().await.map_err(bad)? {
        if field.name() == Some("file") {
            let name = field.file_name().unwrap_or("report.pdf").to_string();
            return Ok((name, field.bytes().await.map_err(bad)?));
        }
    }
    Err(AppError::Invalid("missing file".into()))
}

async fn mine(State(s): State<AppState>, u: CurrentUser) -> Result<Json<Vec<reports::ReportRow>>, AppError> {
    Ok(Json(reports::list_mine(&s.pool, &u.actor).await?))
}

async fn create(State(s): State<AppState>, u: CurrentUser, mp: Multipart) -> Result<(StatusCode, Json<Value>), AppError> {
    let (name, bytes) = read_file(mp).await?;
    let (report, version) = reports::upload(&s.pool, &u.actor, &name, &bytes).await?;
    Ok((StatusCode::CREATED, Json(json!({ "reportId": report, "versionId": version }))))
}

async fn add_version(State(s): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>, mp: Multipart) -> Result<(StatusCode, Json<Value>), AppError> {
    let (name, bytes) = read_file(mp).await?;
    let version = reports::add_version(&s.pool, &u.actor, id, &name, &bytes).await?;
    Ok((StatusCode::CREATED, Json(json!({ "versionId": version }))))
}

async fn versions(State(s): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<Json<Vec<reports::VersionRow>>, AppError> {
    Ok(Json(reports::versions_of(&s.pool, &u.actor, id).await?))
}

async fn withdraw(State(s): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>) -> Result<StatusCode, AppError> {
    reports::withdraw(&s.pool, &u.actor, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct FileQuery {
    inline: Option<String>,
}

async fn file(State(s): State<AppState>, u: CurrentUser, Path(id): Path<Uuid>, Query(q): Query<FileQuery>) -> Result<Response, AppError> {
    let (name, bytes) = reports::get_file(&s.pool, &u.actor, id).await?;
    let disposition = content_disposition(&name, q.inline.as_deref() == Some("1"));
    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
            (header::CACHE_CONTROL, "private, no-store".to_string()),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        bytes,
    )
        .into_response())
}
