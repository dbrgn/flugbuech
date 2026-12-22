ALTER TABLE gliders
    DROP CONSTRAINT unique_serial_number_per_user,
    ADD CONSTRAINT unique_per_user UNIQUE (user_id, manufacturer, model);
