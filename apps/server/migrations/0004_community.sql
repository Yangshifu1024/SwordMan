-- One writer per district. Revision also fences a stale worker on replacement.
CREATE TABLE district_community (
    shard smallint PRIMARY KEY CHECK (shard = 1),
    revision bigint NOT NULL DEFAULT 0,
    directory text NOT NULL DEFAULT '{}'
);
INSERT INTO district_community (shard) VALUES (1);
