pub mod handlers;
pub mod types;

use axum::{Router, routing::get};
use sqlx::PgPool;

pub fn router(pool: PgPool) -> Router {
    Router::new()
        .route("/health", get(handlers::health))
        .route("/stats", get(handlers::stats))
        .route("/swaps", get(handlers::list_swaps))
        .route("/swaps/:signature", get(handlers::get_by_signature))
        .with_state(pool)
}
