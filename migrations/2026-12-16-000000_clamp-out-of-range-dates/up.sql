-- Fix dates and times that the backend can't load. The date/time library
-- jiff supports dates up to 9999-12-31 and timestamps up to 9999-12-30
-- 22:00:00 UTC, while the previously used library chrono supported later
-- ones. (Early values aren't an issue: PostgreSQL itself stops at 4713 BC.)
-- Such values are typos. Move them to the year 9999, keeping the day and
-- time, so that they stand out and can be corrected.

-- Shift the date and times of a flight by the same number of years. Shift in
-- UTC, since shifting a timestamptz depends on the session time zone. The
-- landing time is shifted by the same duration as the launch time, so that
-- the flight duration stays the same (shifting February 29 by years results
-- in February 28).
WITH shifts AS (
    SELECT id, make_interval(years => extract(year FROM launch_date)::int - 9999) AS years
      FROM flights
     WHERE launch_date > '9999-12-31'
)
UPDATE flights
   SET launch_date = (launch_date - shifts.years)::date,
       launch_time = ((launch_time AT TIME ZONE 'UTC') - shifts.years) AT TIME ZONE 'UTC',
       landing_time = CASE WHEN launch_time IS NULL
           THEN ((landing_time AT TIME ZONE 'UTC') - shifts.years) AT TIME ZONE 'UTC'
           ELSE landing_time
               + ((((launch_time AT TIME ZONE 'UTC') - shifts.years) AT TIME ZONE 'UTC') - launch_time)
       END
  FROM shifts
 WHERE flights.id = shifts.id;

-- Times at the very end of the year 9999 still can't be loaded, clear them.
-- Landing is at or after launch, so clearing the landing time first never
-- leaves a landing time without its launch time.
UPDATE flights
   SET landing_time = NULL
 WHERE landing_time > '9999-12-30 22:00:00.999999+00';
UPDATE flights
   SET launch_time = NULL
 WHERE launch_time > '9999-12-30 22:00:00.999999+00';

UPDATE gliders
   SET since = (since - make_interval(years => extract(year FROM since)::int - 9999))::date
 WHERE since > '9999-12-31';
UPDATE gliders
   SET until = (until - make_interval(years => extract(year FROM until)::int - 9999))::date
 WHERE until > '9999-12-31';
