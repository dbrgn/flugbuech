-- Look up the flights of a glider, e.g. for its statistics and the flight
-- time since its last inspection, without scanning all flights
CREATE INDEX flights_glider_id_launch_date ON flights (glider_id, launch_date);
