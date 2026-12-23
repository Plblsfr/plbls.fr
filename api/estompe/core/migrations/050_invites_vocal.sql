CREATE TABLE voice_guests (
    user_id    uuid PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    channel_id uuid NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    since      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX voice_guests_channel ON voice_guests (channel_id);
