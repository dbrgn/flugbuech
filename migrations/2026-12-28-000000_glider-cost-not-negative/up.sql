-- Older versions accepted a negative cost for gliders. The backend rejects it
-- by now, so also ensure it for the existing data.
UPDATE gliders SET cost = 0 WHERE cost < 0;

ALTER TABLE gliders ADD CONSTRAINT gliders_cost_not_negative
    CHECK (cost IS NULL OR cost >= 0);
