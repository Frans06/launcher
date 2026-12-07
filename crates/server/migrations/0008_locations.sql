-- Where each Place is, in degrees. Both columns are set or both are null.
ALTER TABLE place ADD COLUMN latitude REAL CHECK (latitude BETWEEN -90 AND 90);
ALTER TABLE place ADD COLUMN longitude REAL
    CHECK (longitude BETWEEN -180 AND 180)
    CHECK ((latitude IS NULL) = (longitude IS NULL));

-- The office pin on the map. Migration 0009 sets a default; after that only the admin CLI
-- changes it. Both set or both null.
ALTER TABLE settings ADD COLUMN office_latitude REAL
    CHECK (office_latitude BETWEEN -90 AND 90);
ALTER TABLE settings ADD COLUMN office_longitude REAL
    CHECK (office_longitude BETWEEN -180 AND 180)
    CHECK ((office_latitude IS NULL) = (office_longitude IS NULL));
