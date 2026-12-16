pub mod auth;
pub mod config;
mod docs;
pub mod email;
pub mod error;
pub mod jwt;
pub mod state;
pub mod tasks;

use axum::Router;

use crate::state::AppState;

pub fn build_app(state: AppState) -> Router {
    let mut router = Router::new()
        .merge(auth::router(&state.config))
        .merge(tasks::router());
    if state.config.enable_dev_endpoints {
        router = router.merge(docs::router());
    }
    router.with_state(state)
}
