ALTER TABLE server_invites ADD COLUMN opens_access boolean NOT NULL DEFAULT false;

CREATE TABLE invite_access (
    code       text NOT NULL REFERENCES server_invites(code) ON DELETE CASCADE,
    sub        text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (code, sub)
);

CREATE TABLE access_requests (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    sub        text NOT NULL,
    service    text NOT NULL,
    name       text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    refused_at timestamptz,
    UNIQUE (sub, service)
);
