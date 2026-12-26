-- Run with psql -X -f tools/check-archer-migration.sql on a disposable local database.
\set ON_ERROR_STOP on
BEGIN;
CREATE SCHEMA archer_fixture;
SET LOCAL search_path TO archer_fixture;
\ir ../apps/server/migrations/0001_accounts.sql
\ir ../apps/server/migrations/0002_characters.sql
\ir ../apps/server/migrations/0003_world.sql
\ir ../apps/server/migrations/0004_community.sql
\ir ../apps/server/migrations/0005_economy.sql
\ir ../apps/server/migrations/0006_roster.sql
INSERT INTO accounts(username,password_hash) VALUES ('fixture','disabled');
INSERT INTO characters(account,slot,name,world_state,revision) VALUES (1,1,'剑','old',13);
CREATE TEMP TABLE old AS SELECT * FROM characters;
\ir ../apps/server/migrations/0007_archer.sql
DO $$
BEGIN
  ASSERT NOT EXISTS(TABLE old EXCEPT TABLE characters);
  INSERT INTO characters(account,slot,name,school) SELECT 1,i,'行者'||i,
    CASE WHEN i%2=0 THEN 'Archer' ELSE 'Swordsman' END FROM generate_series(2,6) i;
  ASSERT (SELECT count(*) FROM characters WHERE school='Archer')=3;
  BEGIN
    UPDATE characters SET school='Unknown' WHERE slot=1;
    RAISE EXCEPTION 'accepted unknown school';
  EXCEPTION WHEN check_violation THEN NULL;
  END;
  ASSERT NOT EXISTS(TABLE old EXCEPT TABLE characters);
END $$;
ROLLBACK;
