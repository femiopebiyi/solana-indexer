use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use bigdecimal::BigDecimal;
use chrono::{DateTime, Duration, Utc};
use sqlx::{PgPool, Row};

use super::types::*;

const DEFAULT_LIMIT: u32 = 50;
const MAX_LIMIT: u32 = 500;

// ── /health ────────────────────────────────────────────────────────────────
pub async fn health(State(pool): State<PgPool>) -> impl IntoResponse {
    match sqlx::query("SELECT 1").execute(&pool).await {
        Ok(_) => (StatusCode::OK, "ok"),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, "db unreachable"),
    }
}

// ── /stats ─────────────────────────────────────────────────────────────────
pub async fn stats(State(pool): State<PgPool>) -> Result<Json<StatsResponse>, ApiError> {
    let row = sqlx::query(
        r#"
        SELECT
            COUNT(*)::BIGINT                                        AS total_swaps,
            COUNT(*) FILTER (WHERE received_at > now() - interval '1 hour')::BIGINT   AS swaps_last_hour,
            COUNT(*) FILTER (WHERE received_at > now() - interval '1 minute')::BIGINT AS swaps_last_minute,
            MAX(received_at)                                        AS latest_indexed_at
        FROM swaps
        "#,
    )
    .fetch_one(&pool)
    .await
    .map_err(ApiError::from)?;

    Ok(Json(StatsResponse {
        total_swaps: row.try_get("total_swaps").unwrap_or(0),
        swaps_last_hour: row.try_get("swaps_last_hour").unwrap_or(0),
        swaps_last_minute: row.try_get("swaps_last_minute").unwrap_or(0),
        latest_indexed_at: row.try_get("latest_indexed_at").ok(),
    }))
}

// ── /swaps ─────────────────────────────────────────────────────────────────
pub async fn list_swaps(
    State(pool): State<PgPool>,
    Query(params): Query<SwapsQuery>,
) -> Result<Json<SwapsResponse>, ApiError> {
    let limit = params.limit.unwrap_or(DEFAULT_LIMIT).min(MAX_LIMIT) as i64;

    // Build the WHERE clause based on which filters are set.
    // We use parameterised binding for safety — no string interpolation of values.
    let mut sql = String::from(
        r#"
        SELECT signature, log_index, slot, log_type, direction,
               amount_in, amount_out, minimum_out,
               user_source, pool_coin, pool_pc, received_at
        FROM swaps
        WHERE 1=1
        "#,
    );

    let mut bind_index = 1;
    if params.since.is_some() {
        sql.push_str(&format!(" AND received_at < ${bind_index}"));
        bind_index += 1;
    }
    if params.until.is_some() {
        sql.push_str(&format!(" AND received_at > ${bind_index}"));
        bind_index += 1;
    }
    if params.direction.is_some() {
        sql.push_str(&format!(" AND direction = ${bind_index}"));
        bind_index += 1;
    }

    sql.push_str(&format!(" ORDER BY received_at DESC LIMIT ${bind_index}"));

    let mut q = sqlx::query(&sql);
    if let Some(since) = params.since {
        q = q.bind(since);
    }
    if let Some(until) = params.until {
        q = q.bind(until);
    }
    if let Some(dir) = params.direction {
        q = q.bind(dir);
    }
    q = q.bind(limit);

    let rows = q.fetch_all(&pool).await.map_err(ApiError::from)?;

    let swaps: Vec<SwapRow> = rows.into_iter().map(row_to_swap).collect();
    let next_cursor = swaps.last().map(|s| s.received_at);

    Ok(Json(SwapsResponse { swaps, next_cursor }))
}

// ── /swaps/:signature ──────────────────────────────────────────────────────
pub async fn get_by_signature(
    State(pool): State<PgPool>,
    Path(signature): Path<String>,
) -> Result<Json<Vec<SwapRow>>, ApiError> {
    let rows = sqlx::query(
        r#"
        SELECT signature, log_index, slot, log_type, direction,
               amount_in, amount_out, minimum_out,
               user_source, pool_coin, pool_pc, received_at
        FROM swaps
        WHERE signature = $1
        ORDER BY log_index ASC
        "#,
    )
    .bind(&signature)
    .fetch_all(&pool)
    .await
    .map_err(ApiError::from)?;

    if rows.is_empty() {
        return Err(ApiError::NotFound);
    }

    let swaps: Vec<SwapRow> = rows.into_iter().map(row_to_swap).collect();
    Ok(Json(swaps))
}

// ── row → DTO ──────────────────────────────────────────────────────────────
fn row_to_swap(row: sqlx::postgres::PgRow) -> SwapRow {
    let amount_in: BigDecimal = row.try_get("amount_in").unwrap_or_default();
    let amount_out: BigDecimal = row.try_get("amount_out").unwrap_or_default();
    let minimum_out: BigDecimal = row.try_get("minimum_out").unwrap_or_default();
    let user_source: BigDecimal = row.try_get("user_source").unwrap_or_default();
    let pool_coin: BigDecimal = row.try_get("pool_coin").unwrap_or_default();
    let pool_pc: BigDecimal = row.try_get("pool_pc").unwrap_or_default();

    SwapRow {
        signature: row.try_get("signature").unwrap_or_default(),
        log_index: row.try_get("log_index").unwrap_or(0),
        slot: row.try_get("slot").unwrap_or(0),
        log_type: row.try_get("log_type").unwrap_or(0),
        direction: row.try_get("direction").unwrap_or(0),
        amount_in: amount_in.to_string(),
        amount_out: amount_out.to_string(),
        minimum_out: minimum_out.to_string(),
        user_source: user_source.to_string(),
        pool_coin: pool_coin.to_string(),
        pool_pc: pool_pc.to_string(),
        received_at: row.try_get("received_at").unwrap_or_else(|_| Utc::now()),
    }
}

// ── Error type ─────────────────────────────────────────────────────────────
pub enum ApiError {
    NotFound,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        ApiError::Database(e)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        let (status, msg) = match self {
            ApiError::NotFound => (StatusCode::NOT_FOUND, "not found".to_string()),
            ApiError::Database(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("db error: {e}")),
        };
        (status, Json(ErrorResponse { error: msg })).into_response()
    }
}
