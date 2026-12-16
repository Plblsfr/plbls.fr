ALTER TABLE changelog_entries
    ADD COLUMN style text NOT NULL DEFAULT 'standard' CHECK (style IN ('standard', 'majeure')),
    ADD COLUMN big_number text NOT NULL DEFAULT '',
    ADD COLUMN illustration text NOT NULL DEFAULT '',
    ADD COLUMN welcome jsonb NOT NULL DEFAULT '[]';
