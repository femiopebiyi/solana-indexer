# solana-indexer

A real-time indexer for Raydium AMM swap events on Solana mainnet.

Subscribes to the live program-log stream over WebSocket, decodes the binary `ray_log` events, persists them in batches to Postgres, and exposes a query API over HTTP. Built in Rust as a single binary.

## What it does

Streams every Raydium V4 AMM swap (program `675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8`) into a queryable database, including multi-hop swaps and Jupiter-routed transactions. Handles ~3 swaps/sec sustained from mainnet with bounded memory and idempotent writes.

## Architecture
Solana RPC (WebSocket)

│

│  logsSubscribe (mentions Raydium V4)

▼

subscriber task  ──── mpsc::channel (cap 1000) ────►  writer task

▲                                                  │

│ reconnects on drop                               │ batches: 50 rows OR 250ms

│ exponential backoff + jitter                     │ ON CONFLICT DO NOTHING

│                                                  ▼

(auto-recovery)                                     Postgres

│

▼

Axum API

(:3000)

Three async tasks share one `PgPool`. The channel between subscriber and writer provides backpressure; if Postgres falls behind, the subscriber naturally throttles WebSocket reads rather than dropping events or growing unbounded.

## Endpoints

- `GET /health` → `200 ok` if DB reachable, `503` otherwise
- `GET /stats` → total swaps, swaps in last hour, swaps in last minute, latest indexed timestamp
- `GET /swaps?since=...&until=...&direction=...&limit=...` → swap rows, newest first, with cursor for pagination
- `GET /swaps/:signature` → all swap events from a specific transaction (handles multi-hop)

All amount fields are returned as strings to preserve u64 precision in JavaScript clients.

## Running locally

Requirements: Rust 1.75+, a Postgres database (Neon works well).

```bash
# Create the table
psql "$DATABASE_URL" -f schema.sql

# Set the connection string
echo "DATABASE_URL=postgresql://..." > .env

# Run
cargo run
```

The indexer connects to public Solana mainnet RPC by default. The API listens on `0.0.0.0:3000`.

## Schema

```sql
CREATE TABLE swaps (
    signature       TEXT        NOT NULL,
    log_index       SMALLINT    NOT NULL,
    slot            BIGINT      NOT NULL,
    log_type        SMALLINT    NOT NULL,
    direction       SMALLINT    NOT NULL,
    amount_in       NUMERIC(20) NOT NULL,
    amount_out      NUMERIC(20) NOT NULL,
    minimum_out     NUMERIC(20) NOT NULL,
    user_source     NUMERIC(20) NOT NULL,
    pool_coin       NUMERIC(20) NOT NULL,
    pool_pc         NUMERIC(20) NOT NULL,
    received_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (signature, log_index)
);

CREATE INDEX swaps_received_at_idx ON swaps (received_at DESC);
CREATE INDEX swaps_slot_idx        ON swaps (slot);
```

The composite primary key handles multi-hop swaps where one transaction produces multiple `ray_log` events. Pagination uses `received_at < $cursor` which is O(log N) regardless of table depth.

## Known limitations

- Events emitted during a reconnect window are not backfilled. The indexer guarantees live indexing only; historical gap recovery via `getSignaturesForAddress` is on the roadmap.
- The `received_at` timestamp reflects when the indexer wrote the row, not the on-chain block time. For analytics requiring true block time, join against slot → time data from an RPC.
- Single-writer architecture; horizontal scaling would require partitioning the program-id space across multiple instances.

## Tech

Rust · Tokio · `tokio-tungstenite` · `sqlx` · Axum · Postgres
