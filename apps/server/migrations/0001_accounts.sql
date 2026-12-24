CREATE TABLE accounts (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    username text NOT NULL UNIQUE CHECK (username ~ '^[a-z0-9_-]{3,32}$'),
    password_hash text NOT NULL,
    is_admin boolean NOT NULL DEFAULT false,
    enabled boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT now(),
    last_login timestamptz,
    failures integer NOT NULL DEFAULT 0,
    retry_after timestamptz
);
CREATE TABLE sessions (
    digest bytea PRIMARY KEY,
    account bigint NOT NULL REFERENCES accounts,
    expires timestamptz NOT NULL DEFAULT now() + interval '12 hours'
);
CREATE INDEX sessions_account ON sessions(account);
CREATE INDEX sessions_expiry ON sessions(expires);
CREATE TABLE audit (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    at timestamptz NOT NULL DEFAULT now(),
    operator bigint NOT NULL REFERENCES accounts,
    event text NOT NULL,
    target bigint NOT NULL REFERENCES accounts
);
