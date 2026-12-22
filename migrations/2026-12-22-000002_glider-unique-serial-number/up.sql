-- The same glider model can be owned several times, e.g. when buying it
-- again. Gliders with the same name are told apart by a suffix in the
-- application, so only the serial number needs to be unique.
ALTER TABLE gliders
    DROP CONSTRAINT unique_per_user,
    ADD CONSTRAINT unique_serial_number_per_user UNIQUE (user_id, serial_number);
