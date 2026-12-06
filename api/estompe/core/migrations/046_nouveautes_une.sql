ALTER TABLE changelog_entries
    ADD COLUMN warning text NOT NULL DEFAULT '',
    ADD COLUMN highlights text[] NOT NULL DEFAULT '{}';
