-- The team's shared Restriction list. Names are unique ignoring ASCII case.
CREATE TABLE restriction (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (length(trim(name)) > 0)
) STRICT;

-- The Restrictions each member chose for themselves.
CREATE TABLE member_restriction (
    member_id TEXT NOT NULL REFERENCES team_member (id) ON DELETE CASCADE,
    restriction_id TEXT NOT NULL REFERENCES restriction (id),
    PRIMARY KEY (member_id, restriction_id)
) STRICT;

CREATE TABLE place (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    -- One-way minutes from the office, 0 to 120.
    walk_minutes INTEGER NOT NULL CHECK (walk_minutes BETWEEN 0 AND 120),
    -- JSON array of "dine_in", "takeaway" and "delivery"; never empty.
    services TEXT NOT NULL CHECK (json_array_length(services) > 0),
    -- JSON array of restriction ids marked as served. Unlisted means not served.
    served_restriction_ids TEXT NOT NULL CHECK (json_valid(served_restriction_ids))
) STRICT;
