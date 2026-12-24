use crate::{auth::CurrentUser, error::AppError, pdf::{content_disposition, MAX_PDF_BYTES}, reports, state::AppState};
use axum::{
    body::{Body, Bytes},
    extract::{multipart::Multipart, DefaultBodyLimit, Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use futures_util::stream::try_unfold;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

/// 20 MB file limit + 64 KB multipart overhead.
const UPLOAD_LIMIT: usize = MAX_PDF_BYTES + 64 * 1024;

pub fn router() -> Router<AppState> {
    let upload = DefaultBodyLimit::max(UPLOAD_LIMIT);
    Router::new()
        .route("/api/reports/mine", get(mine))
        .route("/api/reports", post(create).layer(upload))
        .route("/api/reports/{id}/versions", get(versions).post(add_version).layer(upload))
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
    let (name, len) = reports::get_file(&s.pool, &u.actor, id).await?;
    // A connection is taken per chunk and released before sending it, so a slow reader holds neither it nor the file.
    let pool = s.pool.clone();
    let chunks = try_unfold(0, move |offset| {
        let pool = pool.clone();
        async move {
            if offset >= len {
                return Ok::<_, AppError>(None);
            }
            let chunk = reports::file_chunk(&pool, id, offset)
                .await
                .inspect_err(|e| tracing::error!(offset, error = %e, "download stopped"))?; // no id: see log_request
            Ok(Some((Bytes::from(chunk), offset + i64::from(reports::FILE_CHUNK))))
        }
    });
    let disposition = content_disposition(&name, q.inline.as_deref() == Some("1"));
    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
            (header::CACHE_CONTROL, "private, no-store".to_string()),
            (header::CONTENT_DISPOSITION, disposition),
            (header::CONTENT_LENGTH, len.to_string()),
        ],
        Body::from_stream(chunks),
    )
        .into_response())
}
