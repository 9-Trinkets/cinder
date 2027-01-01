ALTER TABLE observatory_inspection_audit
    ALTER COLUMN play_id DROP NOT NULL,
    ADD COLUMN bookmark_id UUID,
    ADD CONSTRAINT observatory_inspection_audit_one_subject
        CHECK (num_nonnulls(play_id, bookmark_id) = 1);
