-- Team member accounts. Only the admin CLI writes this table.
CREATE TABLE team_member (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    -- Stored trimmed and lowercased, so sign-in matches regardless of case.
    email TEXT NOT NULL UNIQUE CHECK (email <> '' AND email = lower(trim(email))),
    -- argon2id PHC string.
    password_hash TEXT NOT NULL,
    -- Unix milliseconds. Sessions issued before this are refused.
    password_changed_at INTEGER NOT NULL
) STRICT;
