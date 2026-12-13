pub mod auth;
pub mod me;

use crate::state::AppState;
use axum::Router;

pub fn router() -> Router<AppState> {
    Router::new().merge(auth::router()).merge(me::router())
}
