-- Team-wide settings: one row, created with the v1 defaults.
CREATE TABLE settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    recent_winners_count INTEGER NOT NULL DEFAULT 5,
    voting_close_lead_minutes INTEGER NOT NULL DEFAULT 10,
    eat_minutes INTEGER NOT NULL DEFAULT 30
);

INSERT INTO settings (id) VALUES (1);
