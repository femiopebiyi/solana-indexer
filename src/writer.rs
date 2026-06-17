use std::time::Duration;

use tokio::{sync::mpsc, time::Instant};

use crate::decoder::SwapEvent;

const BATCH_SIZE: usize = 50;
const MAX_WAIT: Duration = Duration::from_millis(250);

pub async fn writer_task(pool: sqlx::PgPool, mut rx: mpsc::Receiver<SwapEvent>) {
    println!("Writer task running (batch={BATCH_SIZE}, max_wait={MAX_WAIT:?})");

    let mut batch: Vec<SwapEvent> = Vec::with_capacity(BATCH_SIZE);
    let mut total_indexed: u64 = 0;
    let started = Instant::now();

    loop {
        let deadline = if batch.is_empty() {
            Instant::now() + Duration::from_secs(3600)
        } else {
            Instant::now() + MAX_WAIT
        };

        tokio::select! {
            maybe_event = rx.recv() => {
                match maybe_event {
                    Some(event) => {
                        batch.push(event);
                        if batch.len() >= BATCH_SIZE {
                            let n = flush_batch(&pool, &mut batch).await;
                            total_indexed += n as u64;
                            log_progress(total_indexed, started);
                        }
                    }
                    None => {
                        if !batch.is_empty() {
                            let n = flush_batch(&pool, &mut batch).await;
                            total_indexed += n as u64;
                        }
                        println!("Writer task exiting. Total indexed: {total_indexed}");
                        return;
                    }
                }
            }
            _ = tokio::time::sleep_until(deadline) => {
                if !batch.is_empty() {
                    let n = flush_batch(&pool, &mut batch).await;
                    total_indexed += n as u64;
                    log_progress(total_indexed, started);
                }
            }
        }
    }
}

fn log_progress(total: u64, started: Instant) {
    if total > 0 && total.is_multiple_of(100) {
        let elapsed_secs = started.elapsed().as_secs_f64().max(1.0);
        let rate = total as f64 / elapsed_secs;
        println!("  [progress] {total} swaps indexed · {rate:.1}/sec avg");
    }
}

async fn flush_batch(pool: &sqlx::PgPool, batch: &mut Vec<SwapEvent>) -> usize {
    if batch.is_empty() {
        return 0;
    }
    let started = Instant::now();
    let count = batch.len();
    match insert_batch(pool, batch).await {
        Ok(()) => {
            let ms = started.elapsed().as_millis();
            // Only log large bursts or slow writes — keep production logs quiet
            if count >= 20 || ms > 800 {
                println!("flushed {count} rows in {ms}ms");
            }
        }
        Err(e) => eprintln!("Batch insert failed ({count} rows): {e}"),
    }
    batch.clear();
    count
}
async fn insert_batch(pool: &sqlx::PgPool, batch: &[SwapEvent]) -> Result<(), sqlx::Error> {
    use bigdecimal::BigDecimal;
    use std::fmt::Write;

    // Build the SQL: INSERT ... VALUES (?,?,...), (?,?,...) ... ON CONFLICT ...
    // 11 columns per row.
    const COLS_PER_ROW: usize = 11;

    let mut sql = String::with_capacity(200 + batch.len() * 80);
    sql.push_str(
        "INSERT INTO swaps (\
            signature, log_index, slot, log_type, direction, \
            amount_in, amount_out, minimum_out, \
            user_source, pool_coin, pool_pc\
         ) VALUES ",
    );

    for i in 0..batch.len() {
        if i > 0 {
            sql.push(',');
        }
        sql.push('(');
        for j in 0..COLS_PER_ROW {
            if j > 0 {
                sql.push(',');
            }
            // Placeholder numbering: $1, $2, ... across all rows
            write!(sql, "${}", i * COLS_PER_ROW + j + 1).unwrap();
        }
        sql.push(')');
    }

    sql.push_str(" ON CONFLICT (signature, log_index) DO NOTHING");

    // Now build the query and bind every value in order
    let mut q = sqlx::query(&sql);
    for event in batch {
        q = q
            .bind(&event.signature)
            .bind(event.log_index)
            .bind(event.slot as i64)
            .bind(event.swap.log_type as i16)
            .bind(event.swap.direction as i16)
            .bind(BigDecimal::from(event.swap.amount_in))
            .bind(BigDecimal::from(event.swap.amount_out))
            .bind(BigDecimal::from(event.swap.minimum_out))
            .bind(BigDecimal::from(event.swap.user_source))
            .bind(BigDecimal::from(event.swap.pool_coin))
            .bind(BigDecimal::from(event.swap.pool_pc));
    }

    q.execute(pool).await?;
    Ok(())
}
