CREATE TABLE IF NOT EXISTS swaps (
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

CREATE INDEX IF NOT EXISTS swaps_received_at_idx ON swaps (received_at DESC);
CREATE INDEX IF NOT EXISTS swaps_slot_idx        ON swaps (slot);