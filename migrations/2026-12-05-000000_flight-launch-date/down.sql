ALTER TABLE flights DROP CONSTRAINT flights_landing_time_consistent;
ALTER TABLE flights DROP CONSTRAINT flights_launch_time_matches_date;
ALTER TABLE flights DROP CONSTRAINT flights_time_requires_date;
ALTER TABLE flights DROP COLUMN launch_date;
