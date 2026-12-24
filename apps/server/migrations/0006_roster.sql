-- Existing slots and character identities are unchanged.
ALTER TABLE characters DROP CONSTRAINT characters_slot_check,
    ADD CONSTRAINT characters_slot_check CHECK (slot BETWEEN 1 AND 6),
    ADD COLUMN school text NOT NULL DEFAULT 'Swordsman' CHECK (school IN ('Swordsman'));
