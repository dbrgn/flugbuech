-- Currencies are ISO 4217 codes, e.g. "CHF". Only the format is checked.
--
-- A cost without a currency is valid, its currency is unknown.
ALTER TABLE gliders
    ADD COLUMN cost_currency TEXT CHECK (cost_currency ~ '^[A-Z]{3}$'),
    ADD CONSTRAINT cost_currency_needs_cost CHECK (cost_currency IS NULL OR cost IS NOT NULL);
ALTER TABLE glider_events
    ADD COLUMN cost_currency TEXT CHECK (cost_currency ~ '^[A-Z]{3}$'),
    ADD CONSTRAINT cost_currency_needs_cost CHECK (cost_currency IS NULL OR cost IS NOT NULL);

-- Preselected when entering costs
ALTER TABLE users
    ADD COLUMN default_currency TEXT CHECK (default_currency ~ '^[A-Z]{3}$');
