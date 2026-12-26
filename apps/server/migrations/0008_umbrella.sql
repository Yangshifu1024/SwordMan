-- Keep legacy rows, their slot numbers and the default school unchanged.
ALTER TABLE characters DROP CONSTRAINT characters_school_check,
    ADD CONSTRAINT characters_school_check CHECK (school IN ('Swordsman','Archer','Umbrella'));
