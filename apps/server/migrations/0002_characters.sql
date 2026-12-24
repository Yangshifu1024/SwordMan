CREATE TABLE characters (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    account bigint NOT NULL REFERENCES accounts,
    shard smallint NOT NULL DEFAULT 1 CHECK (shard = 1),
    slot smallint NOT NULL CHECK (slot BETWEEN 1 AND 3),
    name text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 8),
    level integer NOT NULL DEFAULT 1 CHECK (level > 0),
    xp bigint NOT NULL DEFAULT 0 CHECK (xp >= 0),
    gold bigint NOT NULL DEFAULT 0 CHECK (gold >= 0),
    x integer NOT NULL DEFAULT 0 CHECK (abs(x) <= 10000),
    z integer NOT NULL DEFAULT 0 CHECK (abs(z) <= 10000),
    revision bigint NOT NULL DEFAULT 0,
    epoch integer NOT NULL DEFAULT 0,
    controller bytea REFERENCES sessions(digest) ON DELETE SET NULL,
    lease_until timestamptz,
    updated timestamptz NOT NULL DEFAULT now(),
    UNIQUE (account, shard, slot)
);
CREATE UNIQUE INDEX name_in_shard ON characters(shard,lower(name));
CREATE INDEX active_session ON characters(controller);
CREATE TABLE entries (
    ticket bytea PRIMARY KEY,
    session bytea NOT NULL REFERENCES sessions(digest) ON DELETE CASCADE,
    actor bigint NOT NULL REFERENCES characters,
    expected_epoch integer NOT NULL,
    expires timestamptz NOT NULL DEFAULT now() + interval '30 seconds'
);
CREATE INDEX entries_expiry ON entries(expires);
CREATE INDEX entries_session ON entries(session);
