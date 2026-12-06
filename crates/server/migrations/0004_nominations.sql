-- Nominations: a member's standing suggestion of a Place. Only the Lunch Durable Object
-- sets status to 'won'; a member sets their own to 'withdrawn'.
CREATE TABLE nomination (
    id TEXT PRIMARY KEY,
    place_id TEXT NOT NULL REFERENCES place (id),
    nominator_id TEXT NOT NULL REFERENCES team_member (id) ON DELETE CASCADE,
    status TEXT NOT NULL CHECK (status IN ('open', 'won', 'withdrawn'))
) STRICT;

-- A member has at most one open Nomination of a Place.
CREATE UNIQUE INDEX nomination_open_once ON nomination (place_id, nominator_id)
    WHERE status = 'open';
