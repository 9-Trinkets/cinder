ALTER TABLE observatory_inspection_audit
    DROP CONSTRAINT observatory_inspection_audit_section_check,
    ADD CONSTRAINT observatory_inspection_audit_section_check
        CHECK (section IN ('transcript', 'quests', 'campaign', 'world', 'memory', 'opportunities'));
