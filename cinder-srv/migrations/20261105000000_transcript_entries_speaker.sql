-- Add speaker and target columns to transcript_entries to store structured narrative speech
ALTER TABLE transcript_entries ADD COLUMN IF NOT EXISTS speaker VARCHAR(64);
ALTER TABLE transcript_entries ADD COLUMN IF NOT EXISTS target VARCHAR(64);
