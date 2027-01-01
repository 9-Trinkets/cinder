CREATE TABLE observatory_generation_attempts (
    id UUID PRIMARY KEY,
    operation_id UUID NOT NULL,
    owner_id UUID NOT NULL,
    play_id UUID,
    pack_id TEXT NOT NULL,
    operation TEXT NOT NULL,
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    duration_ms BIGINT NOT NULL CHECK (duration_ms >= 0),
    outcome TEXT NOT NULL CHECK (outcome IN ('succeeded', 'failed', 'cancelled')),
    failure_category TEXT,
    reason TEXT,
    stage TEXT,
    CHECK ((outcome = 'succeeded' AND reason IS NULL AND failure_category IS NULL AND stage IS NULL)
        OR (outcome <> 'succeeded' AND reason IS NOT NULL AND failure_category IS NOT NULL AND stage IS NOT NULL))
);

CREATE INDEX ON observatory_generation_attempts (recorded_at DESC, id DESC);
CREATE INDEX ON observatory_generation_attempts (pack_id, operation, recorded_at DESC);
CREATE INDEX ON observatory_generation_attempts (owner_id, operation_id, recorded_at DESC);
