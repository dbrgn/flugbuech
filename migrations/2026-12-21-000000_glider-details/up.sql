CREATE DOMAIN glider_certification AS TEXT
CHECK (
    VALUE IN (
        'en_a',
        'en_b',
        'en_c',
        'en_d',
        'ccc',
        'ltf_1',
        'ltf_1_2',
        'ltf_2',
        'ltf_2_3',
        'ltf_3',
        'uncertified',
        'other'
    )
);

ALTER TABLE gliders
    ADD COLUMN serial_number TEXT,
    ADD COLUMN size TEXT,
    ADD COLUMN color TEXT,
    ADD COLUMN certification glider_certification,
    ADD COLUMN weight_range TEXT,
    ADD COLUMN year_of_manufacture INTEGER
        CHECK (year_of_manufacture IS NULL OR year_of_manufacture BETWEEN 1900 AND 2100),
    ADD COLUMN prior_flights INTEGER CHECK (prior_flights IS NULL OR prior_flights >= 0),
    ADD COLUMN prior_hours INTEGER CHECK (prior_hours IS NULL OR prior_hours >= 0);
