CREATE TABLE gameplay_events (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    player_id UUID NOT NULL REFERENCES players(id) ON DELETE CASCADE,
    -- A save slot can be deleted or restored without changing event history.
    play_id UUID NOT NULL,
    pack_id TEXT NOT NULL,
    operation_id UUID NOT NULL,
    turn_number BIGINT NOT NULL CHECK (turn_number >= 0),
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    payload JSONB NOT NULL,
    event_type TEXT GENERATED ALWAYS AS (payload ->> 'type') STORED NOT NULL
);

CREATE INDEX gameplay_events_pack_type_time ON gameplay_events (pack_id, event_type, occurred_at);
CREATE INDEX gameplay_events_player ON gameplay_events (player_id);
