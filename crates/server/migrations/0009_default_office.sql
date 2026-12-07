-- The default office: 19 Charlotte St, Toronto, ON M5V 2H5. Applies only when no office is
-- set when this migration runs; after that only the admin CLI changes the office.
UPDATE settings
SET office_latitude = 43.6465784, office_longitude = -79.3938846
WHERE id = 1 AND office_latitude IS NULL;
