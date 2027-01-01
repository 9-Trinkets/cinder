ALTER TABLE players ADD COLUMN can_inspect_plays BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE players ADD CONSTRAINT play_inspector_requires_admin CHECK (is_admin OR NOT can_inspect_plays);

-- Keep identifiers even if an account or save is later deleted; no content is copied.
CREATE TABLE observatory_inspection_audit (
    id BIGSERIAL PRIMARY KEY,
    inspector_id UUID NOT NULL,
    owner_id UUID NOT NULL,
    play_id UUID NOT NULL,
    section TEXT NOT NULL CHECK (section IN ('transcript', 'quests', 'campaign', 'world')),
    viewed_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX ON observatory_inspection_audit (viewed_at);
