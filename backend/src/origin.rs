use crate::{error::AppError, state::AppState};
use axum::{extract::{Request, State}, http::Method, middleware::Next, response::{IntoResponse, Response}};
use subtle::ConstantTimeEq;

pub async fn check_origin(State(state): State<AppState>, req: Request, next: Next) -> Response {
    if matches!(*req.method(), Method::POST | Method::PUT | Method::PATCH | Method::DELETE) {
        let ok = req
            .headers()
            .get("origin")
            .is_some_and(|o| o.as_bytes().ct_eq(state.config.app_origin.as_bytes()).into());
        if !ok {
            return AppError::BadOrigin.into_response();
        }
    }
    next.run(req).await
}
