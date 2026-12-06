-- A Visit: the team went to a Place because it won that day's Lunch. Only the Lunch
-- Durable Object writes it.
CREATE TABLE visit (
    place_id TEXT NOT NULL REFERENCES place (id),
    date TEXT NOT NULL REFERENCES lunch (date),
    PRIMARY KEY (date)
) STRICT;
