ALTER TABLE messages ADD COLUMN envoi_id uuid;
CREATE UNIQUE INDEX messages_envoi_unique ON messages (author_id, envoi_id) WHERE envoi_id IS NOT NULL;
