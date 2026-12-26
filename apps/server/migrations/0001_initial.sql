-- MySQL 8.0 baseline schema (InnoDB, utf8mb4, UTC timestamps via DATETIME(6)).
-- All tables declare explicit PRIMARY KEYs for cloud MySQL sql_require_primary_key compatibility.

CREATE TABLE accounts (
    id BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    username VARCHAR(32) CHARACTER SET ascii COLLATE ascii_general_ci NOT NULL,
    password_hash VARCHAR(255) NOT NULL,
    is_admin TINYINT(1) NOT NULL DEFAULT 0,
    enabled TINYINT(1) NOT NULL DEFAULT 1,
    created_at DATETIME(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    last_login DATETIME(6) NULL,
    failures INT NOT NULL DEFAULT 0,
    retry_after DATETIME(6) NULL,
    UNIQUE KEY accounts_username_key (username),
    CONSTRAINT accounts_username_check CHECK (REGEXP_LIKE(username, '^[a-z0-9_-]{3,32}$', 'c'))
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

CREATE TABLE sessions (
    digest VARBINARY(32) NOT NULL PRIMARY KEY,
    account BIGINT NOT NULL,
    expires DATETIME(6) NOT NULL,
    KEY sessions_account (account),
    KEY sessions_expiry (expires),
    CONSTRAINT sessions_account_fkey FOREIGN KEY (account) REFERENCES accounts(id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

CREATE TABLE audit (
    id BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    at DATETIME(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    operator BIGINT NOT NULL,
    event VARCHAR(255) NOT NULL,
    target BIGINT NOT NULL,
    CONSTRAINT audit_operator_fkey FOREIGN KEY (operator) REFERENCES accounts(id),
    CONSTRAINT audit_target_fkey FOREIGN KEY (target) REFERENCES accounts(id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

CREATE TABLE characters (
    id BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    account BIGINT NOT NULL,
    shard SMALLINT NOT NULL DEFAULT 1,
    slot SMALLINT NOT NULL,
    name VARCHAR(8) NOT NULL,
    name_lower VARCHAR(8) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin GENERATED ALWAYS AS (LOWER(name)) STORED NOT NULL,
    level INT NOT NULL DEFAULT 1,
    xp BIGINT NOT NULL DEFAULT 0,
    gold BIGINT NOT NULL DEFAULT 0,
    x INT NOT NULL DEFAULT 0,
    z INT NOT NULL DEFAULT 0,
    revision BIGINT NOT NULL DEFAULT 0,
    epoch INT NOT NULL DEFAULT 0,
    controller VARBINARY(32) NULL,
    lease_until DATETIME(6) NULL,
    updated DATETIME(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    world_state LONGTEXT NULL,
    hosted_until DATETIME(6) NULL,
    school VARCHAR(32) NOT NULL DEFAULT 'Swordsman',
    UNIQUE KEY characters_account_shard_slot_key (account, shard, slot),
    UNIQUE KEY name_in_shard (shard, name_lower),
    KEY active_session (controller),
    CONSTRAINT characters_account_fkey FOREIGN KEY (account) REFERENCES accounts(id),
    CONSTRAINT characters_controller_fkey FOREIGN KEY (controller) REFERENCES sessions(digest) ON DELETE SET NULL,
    CONSTRAINT characters_shard_check CHECK (shard = 1),
    CONSTRAINT characters_slot_check CHECK (slot BETWEEN 1 AND 6),
    CONSTRAINT characters_name_check CHECK (CHAR_LENGTH(name) BETWEEN 1 AND 8),
    CONSTRAINT characters_level_check CHECK (level > 0),
    CONSTRAINT characters_xp_check CHECK (xp >= 0),
    CONSTRAINT characters_gold_check CHECK (gold >= 0),
    CONSTRAINT characters_x_check CHECK (ABS(x) <= 10000),
    CONSTRAINT characters_z_check CHECK (ABS(z) <= 10000),
    CONSTRAINT characters_school_check CHECK (school IN ('Swordsman', 'Archer', 'Umbrella'))
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

CREATE TABLE entries (
    ticket VARBINARY(32) NOT NULL PRIMARY KEY,
    session VARBINARY(32) NOT NULL,
    actor BIGINT NOT NULL,
    expected_epoch INT NOT NULL,
    expires DATETIME(6) NOT NULL,
    KEY entries_expiry (expires),
    KEY entries_session (session),
    KEY entries_actor (actor),
    CONSTRAINT entries_session_fkey FOREIGN KEY (session) REFERENCES sessions(digest) ON DELETE CASCADE,
    CONSTRAINT entries_actor_fkey FOREIGN KEY (actor) REFERENCES characters(id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

CREATE TABLE district_community (
    shard SMALLINT NOT NULL PRIMARY KEY,
    revision BIGINT NOT NULL DEFAULT 0,
    directory LONGTEXT NOT NULL,
    CONSTRAINT district_community_shard_check CHECK (shard = 1)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

INSERT INTO district_community (shard, directory) VALUES (1, '{}');

CREATE TABLE economy (
    shard INT NOT NULL PRIMARY KEY,
    revision BIGINT NOT NULL DEFAULT 0,
    ledger LONGTEXT NOT NULL,
    CONSTRAINT economy_shard_check CHECK (shard = 1)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

INSERT INTO economy (shard, ledger) VALUES (1, '{"serial":0,"lots":{},"pending":{},"nonce":{}}');

CREATE TABLE economy_events (
    id BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    at DATETIME(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    detail TEXT NOT NULL,
    KEY economy_events_at (at)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;
