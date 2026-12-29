ALTER TABLE accounts ADD COLUMN suspended boolean NOT NULL DEFAULT false;
CREATE TABLE access_requests (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    sub        text NOT NULL CHECK (length(sub) BETWEEN 1 AND 200),
    permission text NOT NULL,
    name       text NOT NULL DEFAULT '',
    created_at timestamptz NOT NULL DEFAULT now(),
    refused_at timestamptz,
    UNIQUE (sub, permission)
);
