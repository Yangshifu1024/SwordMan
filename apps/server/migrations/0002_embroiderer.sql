ALTER TABLE characters
    DROP CHECK characters_school_check,
    ADD CONSTRAINT characters_school_v2_check
        CHECK (school IN ('Swordsman', 'Archer', 'Umbrella', 'Embroiderer'));
