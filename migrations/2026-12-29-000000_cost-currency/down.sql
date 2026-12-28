ALTER TABLE users
    DROP COLUMN default_currency;
ALTER TABLE glider_events
    DROP CONSTRAINT cost_currency_needs_cost,
    DROP COLUMN cost_currency;
ALTER TABLE gliders
    DROP CONSTRAINT cost_currency_needs_cost,
    DROP COLUMN cost_currency;
