CREATE DOMAIN glider_event_document_type AS TEXT
CHECK (VALUE IN ('application/pdf', 'image/png', 'image/jpeg'));

CREATE TABLE glider_event_documents (
    id SERIAL PRIMARY KEY,
    glider_event_id INTEGER NOT NULL REFERENCES glider_events(id) ON DELETE CASCADE,
    filename TEXT NOT NULL CHECK (length(filename) BETWEEN 1 AND 255),
    content_type glider_event_document_type NOT NULL,
    size_bytes INTEGER NOT NULL CHECK (size_bytes BETWEEN 1 AND 8388608),
    uploaded_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    data BYTEA NOT NULL
);

CREATE INDEX glider_event_documents_event
    ON glider_event_documents (glider_event_id, id);
