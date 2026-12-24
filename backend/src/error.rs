use axum::{http::StatusCode, response::{IntoResponse, Response}, Json};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("not found")] NotFound,
    #[error("unauthenticated")] Unauthenticated,
    #[error("must change password")] MustChangePassword,
    #[error("bad origin")] BadOrigin,
    #[error("not a pdf")] NotPdf,
    #[error("too large")] TooLarge,
    #[error("file name too long")] NameTooLong,
    #[error("not pending")] NotPending,
    #[error("comment too short")] CommentTooShort,
    #[error("comment too long")] CommentTooLong,
    #[error("quota exceeded")] QuotaExceeded,
    #[error("too many attempts")] TooManyAttempts,
    #[error("email taken")] EmailTaken,
    #[error("manager cycle")] ManagerCycle,
    #[error("self deactivate")] SelfDeactivate,
    #[error("self demote")] SelfDemote,
    #[error("department name taken")] DepartmentNameTaken,
    #[error("department not empty")] DepartmentNotEmpty,
    #[error("wrong current password")] WrongCurrent,
    #[error("password too short")] PasswordTooShort,
    #[error("same as old password")] SameAsOld,
    #[error("invalid: {0}")] Invalid(String),
    #[error(transparent)] Db(#[from] sqlx::Error),
}

impl AppError {
    fn status_code(&self) -> (StatusCode, &'static str) {
        use AppError::*;
        match self {
            NotFound => (StatusCode::NOT_FOUND, "NOT_FOUND"),
            Unauthenticated => (StatusCode::UNAUTHORIZED, "UNAUTHENTICATED"),
            MustChangePassword => (StatusCode::FORBIDDEN, "MUST_CHANGE_PASSWORD"),
            BadOrigin => (StatusCode::FORBIDDEN, "BAD_ORIGIN"),
            TooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "TOO_LARGE"),
            NotPending => (StatusCode::CONFLICT, "NOT_PENDING"),
            TooManyAttempts => (StatusCode::TOO_MANY_REQUESTS, "TOO_MANY_ATTEMPTS"),
            DepartmentNotEmpty => (StatusCode::CONFLICT, "DEPARTMENT_NOT_EMPTY"),
            NameTooLong => (StatusCode::UNPROCESSABLE_ENTITY, "NAME_TOO_LONG"),
            NotPdf => (StatusCode::UNPROCESSABLE_ENTITY, "NOT_PDF"),
            CommentTooShort => (StatusCode::UNPROCESSABLE_ENTITY, "COMMENT_TOO_SHORT"),
            CommentTooLong => (StatusCode::UNPROCESSABLE_ENTITY, "COMMENT_TOO_LONG"),
            QuotaExceeded => (StatusCode::UNPROCESSABLE_ENTITY, "QUOTA_EXCEEDED"),
            EmailTaken => (StatusCode::UNPROCESSABLE_ENTITY, "EMAIL_TAKEN"),
            ManagerCycle => (StatusCode::UNPROCESSABLE_ENTITY, "MANAGER_CYCLE"),
            SelfDeactivate => (StatusCode::UNPROCESSABLE_ENTITY, "SELF_DEACTIVATE"),
            SelfDemote => (StatusCode::UNPROCESSABLE_ENTITY, "SELF_DEMOTE"),
            DepartmentNameTaken => (StatusCode::UNPROCESSABLE_ENTITY, "DEPARTMENT_NAME_TAKEN"),
            WrongCurrent => (StatusCode::UNPROCESSABLE_ENTITY, "WRONG_CURRENT"),
            PasswordTooShort => (StatusCode::UNPROCESSABLE_ENTITY, "PASSWORD_TOO_SHORT"),
            SameAsOld => (StatusCode::UNPROCESSABLE_ENTITY, "SAME_AS_OLD"),
            Invalid(_) => (StatusCode::UNPROCESSABLE_ENTITY, "INVALID"),
            Db(_) => (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL"),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        if let AppError::Db(e) = &self {
            tracing::error!("database error: {e}");
        }
        let (status, code) = self.status_code();
        (status, Json(serde_json::json!({ "error": code }))).into_response()
    }
}
