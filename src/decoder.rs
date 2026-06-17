use base64::Engine;
use base64::engine::general_purpose::STANDARD;

#[allow(dead_code)]
#[derive(Debug)]
pub struct RaydiumSwap {
    pub log_type: u8,
    pub amount_in: u64,
    pub minimum_out: u64,
    pub direction: u64,
    pub user_source: u64,
    pub pool_coin: u64,
    pub pool_pc: u64,
    pub amount_out: u64,
}

#[allow(dead_code)]
#[derive(Debug)]
pub struct SwapEvent {
    pub signature: String,
    pub slot: u64,
    pub log_index: i16,
    pub swap: RaydiumSwap,
}

pub fn decode_ray_log(encoded: &str) -> Option<RaydiumSwap> {
    let bytes = STANDARD.decode(encoded).ok()?;
    if bytes.len() < 57 {
        return None;
    }
    Some(RaydiumSwap {
        log_type: bytes[0],
        amount_in: u64::from_le_bytes(bytes[1..9].try_into().ok()?),
        minimum_out: u64::from_le_bytes(bytes[9..17].try_into().ok()?),
        direction: u64::from_le_bytes(bytes[17..25].try_into().ok()?),
        user_source: u64::from_le_bytes(bytes[25..33].try_into().ok()?),
        pool_coin: u64::from_le_bytes(bytes[33..41].try_into().ok()?),
        pool_pc: u64::from_le_bytes(bytes[41..49].try_into().ok()?),
        amount_out: u64::from_le_bytes(bytes[49..57].try_into().ok()?),
    })
}

pub fn extract_swap_events(signature: String, slot: u64, logs: &[String]) -> Vec<SwapEvent> {
    let mut log_index: i16 = 0;

    logs.iter()
        .filter_map(|line| {
            let payload = line.strip_prefix("Program log: ray_log: ")?;
            let swap = decode_ray_log(payload)?;
            let idx = log_index;
            log_index += 1;
            Some(SwapEvent {
                signature: signature.clone(),
                slot,
                log_index: idx,
                swap,
            })
        })
        .collect()
}
