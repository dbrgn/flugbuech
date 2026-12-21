CREATE DOMAIN glider_event_type AS TEXT
CHECK (
    VALUE IN (
        'official_inspection',
        'professional_inspection',
        'self_inspection',
        'repair',
        'tree_landing',
        'other_incident',
        'other'
    )
);

CREATE TABLE glider_events (
    id SERIAL PRIMARY KEY,
    glider_id INTEGER NOT NULL REFERENCES gliders(id) ON DELETE CASCADE,
    event_type glider_event_type NOT NULL,
    event_date DATE NOT NULL,
    performed_by TEXT,
    cost INTEGER CHECK (cost IS NULL OR cost >= 0),
    notes TEXT,
    flight_id INTEGER REFERENCES flights(id) ON DELETE SET NULL,
    counts_for_next_inspection BOOLEAN NOT NULL DEFAULT FALSE,
    next_inspection_months INTEGER CHECK (next_inspection_months IS NULL OR next_inspection_months BETWEEN 1 AND 120),
    next_inspection_hours INTEGER CHECK (next_inspection_hours IS NULL OR next_inspection_hours > 0),
    CONSTRAINT professional_eligibility CHECK (
        NOT counts_for_next_inspection OR event_type = 'professional_inspection'
    ),
    -- Self-inspections and incidents aren't performed by anyone and have no cost
    CONSTRAINT performer_and_cost_eligibility CHECK (
        (performed_by IS NULL AND cost IS NULL)
        OR event_type IN ('official_inspection', 'professional_inspection', 'repair', 'other')
    ),
    -- Only incidents happen during a flight
    CONSTRAINT flight_link_eligibility CHECK (
        flight_id IS NULL OR event_type IN ('tree_landing', 'other_incident')
    ),
    CONSTRAINT next_inspection_eligibility CHECK (
        (next_inspection_months IS NULL AND next_inspection_hours IS NULL)
        OR event_type = 'official_inspection'
        OR (event_type = 'professional_inspection' AND counts_for_next_inspection)
    )
);

CREATE INDEX glider_events_glider_history
    ON glider_events (glider_id, event_date DESC, id DESC);
