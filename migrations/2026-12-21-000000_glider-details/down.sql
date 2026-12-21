ALTER TABLE gliders
    DROP COLUMN serial_number,
    DROP COLUMN size,
    DROP COLUMN color,
    DROP COLUMN certification,
    DROP COLUMN weight_range,
    DROP COLUMN year_of_manufacture,
    DROP COLUMN prior_flights,
    DROP COLUMN prior_hours;

DROP DOMAIN glider_certification;
