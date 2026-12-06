-- One row per voter of a Lunch. Only the Lunch Durable Object writes this table.
CREATE TABLE vote (
    lunch_date TEXT NOT NULL REFERENCES lunch (date),
    member_id TEXT NOT NULL,
    -- Order of the member's first Vote, from 0.
    position INTEGER NOT NULL,
    -- JSON array of Place ids, sorted. May name Places that are not Candidates.
    approved_place_ids TEXT NOT NULL CHECK (json_valid(approved_place_ids)),
    PRIMARY KEY (lunch_date, member_id)
) STRICT;
