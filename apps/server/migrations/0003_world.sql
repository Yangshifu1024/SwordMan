-- Server-generated character state. Existing characters initialize on first entry.
ALTER TABLE characters ADD COLUMN world_state text;
