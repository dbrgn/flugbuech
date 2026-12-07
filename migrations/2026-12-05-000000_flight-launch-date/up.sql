-- Store the flight date separately, so that a flight can have a date
-- without launch and/or landing time. All dates and times are UTC.
ALTER TABLE flights ADD COLUMN launch_date DATE NULL;

-- Backfill the date from existing timestamps. Falling back to the landing
-- time covers legacy flights that only have a landing time.
UPDATE flights
   SET launch_date = (COALESCE(launch_time, landing_time) AT TIME ZONE 'UTC')::date
 WHERE launch_time IS NOT NULL OR landing_time IS NOT NULL;

-- Previously, launch and landing time were always stored on the same date.
-- A landing before launch therefore means that the landing was on the next day.
-- Shift by exactly 24 hours: Adding '1 day' to a timestamptz depends on the
-- session time zone and may add 23 or 25 hours across a DST change.
UPDATE flights
   SET landing_time = landing_time + interval '24 hours'
 WHERE launch_time IS NOT NULL
   AND landing_time IS NOT NULL
   AND landing_time < launch_time;

-- A time requires a date
ALTER TABLE flights ADD CONSTRAINT flights_time_requires_date
    CHECK (launch_date IS NOT NULL OR (launch_time IS NULL AND landing_time IS NULL));

-- Launch time lies on launch_date (UTC)
ALTER TABLE flights ADD CONSTRAINT flights_launch_time_matches_date
    CHECK (launch_time IS NULL OR (launch_time AT TIME ZONE 'UTC')::date = launch_date);

-- Landing time is consistent with the known data
ALTER TABLE flights ADD CONSTRAINT flights_landing_time_consistent
    CHECK (landing_time IS NULL OR (
        CASE WHEN launch_time IS NULL
            -- Without launch time, a midnight crossing can't be inferred
            THEN (landing_time AT TIME ZONE 'UTC')::date = launch_date
            -- With launch time, landing is at or after launch, less than 24h later
            ELSE landing_time >= launch_time AND landing_time < launch_time + interval '24 hours'
        END));
