pub mod auth;
pub mod hr_admin;
pub mod hr_people;
pub mod me;
pub mod reports;
pub mod reviews;
pub mod team;

use crate::state::AppState;
use axum::Router;

pub fn router() -> Router<AppState> {
    Router::new().merge(auth::router()).merge(me::router()).merge(hr_admin::router()).merge(hr_people::router())
        .merge(reports::router())
        .merge(reviews::router())
        .merge(team::router())
}
