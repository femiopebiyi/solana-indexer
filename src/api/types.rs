use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct SwapsQuery {
    pub since: Option<DateTime<Utc>>,
    pub until: Option<DateTime<Utc>>,
    pub direction: Option<i16>,
    pub limit: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct SwapRow {
    pub signature: String,
    pub log_index: i16,
    pub slot: i64,
    pub log_type: i16,
    pub direction: i16,
    pub amount_in: String,
    pub amount_out: String,
    pub minimum_out: String,
    pub user_source: String,
    pub pool_coin: String,
    pub pool_pc: String,
    pub received_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct SwapsResponse {
    pub swaps: Vec<SwapRow>,
    pub next_cursor: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
pub struct StatsResponse {
    pub total_swaps: i64,
    pub swaps_last_hour: i64,
    pub swaps_last_minute: i64,
    pub latest_indexed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: String,
}
