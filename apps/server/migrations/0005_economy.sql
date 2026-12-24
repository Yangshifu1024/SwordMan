CREATE TABLE economy (
    shard integer PRIMARY KEY CHECK(shard=1),
    revision bigint NOT NULL DEFAULT 0,
    ledger text NOT NULL
);
INSERT INTO economy(shard,ledger) VALUES (1,'{"serial":0,"lots":{},"pending":{},"nonce":{}}');
CREATE TABLE economy_events(
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    at timestamptz NOT NULL DEFAULT now(),
    detail text NOT NULL
);
ALTER TABLE characters ADD COLUMN hosted_until timestamptz;
