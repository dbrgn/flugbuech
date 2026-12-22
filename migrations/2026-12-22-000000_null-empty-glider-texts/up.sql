-- The glider form used to store empty source and comment fields as empty
-- strings instead of NULL
UPDATE gliders SET source = NULL WHERE trim(source) = '';
UPDATE gliders SET comment = NULL WHERE trim(comment) = '';
