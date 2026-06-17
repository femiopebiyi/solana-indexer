use futures_util::{SinkExt, StreamExt};
use rand::Rng;
use serde_json::json;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};

use crate::decoder::{self, SwapEvent};

const RPC_WS: &str = "wss://api.mainnet-beta.solana.com/";
const RAYDIUM_V4: &str = "675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8";

pub async fn run_subscriber_forever(tx: mpsc::Sender<SwapEvent>) {
    let initial_backoff = Duration::from_secs(1);
    let max_backoff = Duration::from_secs(60);
    let mut backoff = initial_backoff;

    loop {
        let started_at = std::time::Instant::now();
        match one_cycle(&tx).await {
            Ok(()) => {
                println!("Subscriber exited cleanly.");
                break;
            }
            Err(e) => {
                if started_at.elapsed() > Duration::from_secs(30) {
                    backoff = initial_backoff;
                }
                let jitter_ms = rand::thread_rng().gen_range(0..500);
                let sleep_for = backoff + Duration::from_millis(jitter_ms);
                eprintln!(
                    "Subscriber error: {e}. Reconnecting in {:.1}s",
                    sleep_for.as_secs_f64()
                );
                tokio::time::sleep(sleep_for).await;
                backoff = (backoff * 2).min(max_backoff);
            }
        }
    }
}

async fn one_cycle(tx: &mpsc::Sender<SwapEvent>) -> anyhow::Result<()> {
    println!("Subscriber: connecting to {}", RPC_WS);
    let (ws_stream, _) = connect_async(RPC_WS).await?;
    let (mut write, mut read) = ws_stream.split();

    let subscribe_msg = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "logsSubscribe",
        "params": [
            { "mentions": [RAYDIUM_V4] },
            { "commitment": "confirmed" }
        ]
    });

    write
        .send(Message::Text(subscribe_msg.to_string().into()))
        .await?;
    println!("Subscribed. Listening for events...");

    while let Some(msg) = read.next().await {
        match msg {
            Ok(Message::Text(text)) => {
                let parsed: serde_json::Value = match serde_json::from_str(&text) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                if parsed.get("method").is_none() {
                    continue;
                }

                let signature = parsed
                    .pointer("/params/result/value/signature")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let slot = parsed
                    .pointer("/params/result/context/slot")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let logs: Vec<String> = parsed
                    .pointer("/params/result/value/logs")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();

                let events = decoder::extract_swap_events(signature, slot, &logs);
                for event in events {
                    if tx.send(event).await.is_err() {
                        return Ok(());
                    }
                }
            }
            Ok(Message::Ping(_)) => {}
            Ok(Message::Close(frame)) => {
                return Err(anyhow::anyhow!("Server closed connection: {:?}", frame));
            }
            Err(e) => return Err(anyhow::anyhow!("WebSocket read error: {e}")),
            _ => {}
        }
    }

    Err(anyhow::anyhow!("WebSocket stream ended unexpectedly"))
}
