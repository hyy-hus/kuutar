-- A fixed last date becomes a booking window type ('until'), so a resource has one place
-- that says how far ahead it can be reserved (#36). Additive: existing reservable_until
-- dates are copied, and the column itself is kept (no longer read by the application).

ALTER TABLE resources ADD COLUMN booking_window_until DATE;
ALTER TABLE booking_settings ADD COLUMN booking_window_until DATE;

ALTER TABLE resources DROP CONSTRAINT resources_booking_window_valid;
ALTER TABLE resources ADD CONSTRAINT resources_booking_window_valid CHECK (
    booking_window_type IN ('default', 'none')
    OR (booking_window_type = 'rolling' AND booking_window_days BETWEEN 1 AND 3650)
    OR (booking_window_type = 'steps'
        AND booking_window_months BETWEEN 1 AND 60
        AND booking_window_open_day BETWEEN 1 AND 28
        AND booking_window_open_time IS NOT NULL)
    OR (booking_window_type = 'until' AND booking_window_until IS NOT NULL)
);

ALTER TABLE booking_settings DROP CONSTRAINT booking_settings_window_valid;
ALTER TABLE booking_settings ADD CONSTRAINT booking_settings_window_valid CHECK (
    booking_window_type = 'none'
    OR (booking_window_type = 'rolling' AND booking_window_days BETWEEN 1 AND 3650)
    OR (booking_window_type = 'steps'
        AND booking_window_months BETWEEN 1 AND 60
        AND booking_window_open_day BETWEEN 1 AND 28
        AND booking_window_open_time IS NOT NULL)
    OR (booking_window_type = 'until' AND booking_window_until IS NOT NULL)
);

-- The form stored the chosen day as 23:59:59.999 UTC, so its UTC date is the day picked.
-- Only resources that still follow the default get it (all of them, before this release).
COMMENT ON COLUMN resources.reservable_until IS
    'Legacy: copied into booking_window_until by 20261203130000; not read by the application';
UPDATE resources
SET booking_window_type = 'until',
    booking_window_until = (reservable_until AT TIME ZONE 'UTC')::date
WHERE reservable_until IS NOT NULL
  AND booking_window_type = 'default';
