-- One row per day that has a Lunch. Only the Lunch Durable Object writes these tables.
CREATE TABLE lunch (
    -- The team's local calendar day, YYYY-MM-DD.
    date TEXT PRIMARY KEY CHECK (date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    format TEXT NOT NULL CHECK (format IN ('eat_out', 'order_in')),
    -- Unix milliseconds.
    departure_time INTEGER NOT NULL,
    started_by TEXT NOT NULL,
    format_locked INTEGER NOT NULL CHECK (format_locked IN (0, 1)),
    status TEXT NOT NULL CHECK (status IN ('open', 'closed')),
    winner_place_id TEXT
) STRICT;

CREATE TABLE attendance (
    lunch_date TEXT NOT NULL REFERENCES lunch (date),
    member_id TEXT NOT NULL,
    -- Join order, from 0.
    position INTEGER NOT NULL,
    -- Unix milliseconds, or NULL for no Time limit.
    time_limit INTEGER,
    PRIMARY KEY (lunch_date, member_id)
) STRICT;
