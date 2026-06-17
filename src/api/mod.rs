pub mod handlers;
pub mod types;

use axum::{Router, routing::get};
use sqlx::PgPool;
use tower_http::cors::{Any, CorsLayer};

pub fn router(pool: PgPool) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/health", get(handlers::health))
        .route("/stats", get(handlers::stats))
        .route("/swaps", get(handlers::list_swaps))
        .route("/swaps/:signature", get(handlers::get_by_signature))
        .layer(cors)
        .with_state(pool)
}
