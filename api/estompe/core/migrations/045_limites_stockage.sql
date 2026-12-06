CREATE TABLE storage_limits (
    key        text PRIMARY KEY,
    bytes      bigint NOT NULL CHECK (bytes > 0),
    updated_at timestamptz NOT NULL DEFAULT now()
);
