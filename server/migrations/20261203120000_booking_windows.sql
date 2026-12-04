-- Booking windows (#36): how far ahead non-admins can reserve. Purely additive: every
-- resource follows the system-wide default, which starts as 'none' (no limit), so nothing
-- changes until an admin sets a rule. The fixed `reservable_until` date stays as an extra cap.
--
-- Rule types:
--   none     no window
--   rolling  `days` ahead of now (to the end of that day)
--   steps    `months` whole months ahead; the next month opens on `open_day` at
--            `open_time` (Europe/Helsinki)
--   default  (resources only) follow booking_settings

ALTER TABLE resources
    ADD COLUMN booking_window_type TEXT NOT NULL DEFAULT 'default',
    ADD COLUMN booking_window_days INTEGER,
    ADD COLUMN booking_window_months INTEGER,
    ADD COLUMN booking_window_open_day SMALLINT,
    ADD COLUMN booking_window_open_time TIME,
    ADD CONSTRAINT resources_booking_window_valid CHECK (
        booking_window_type IN ('default', 'none')
        OR (booking_window_type = 'rolling' AND booking_window_days BETWEEN 1 AND 3650)
        OR (booking_window_type = 'steps'
            AND booking_window_months BETWEEN 1 AND 60
            AND booking_window_open_day BETWEEN 1 AND 28
            AND booking_window_open_time IS NOT NULL)
    );

-- Single-row table for system-wide booking settings
CREATE TABLE booking_settings (
    id BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (id),
    booking_window_type TEXT NOT NULL DEFAULT 'none',
    booking_window_days INTEGER,
    booking_window_months INTEGER,
    booking_window_open_day SMALLINT,
    booking_window_open_time TIME,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT booking_settings_window_valid CHECK (
        booking_window_type = 'none'
        OR (booking_window_type = 'rolling' AND booking_window_days BETWEEN 1 AND 3650)
        OR (booking_window_type = 'steps'
            AND booking_window_months BETWEEN 1 AND 60
            AND booking_window_open_day BETWEEN 1 AND 28
            AND booking_window_open_time IS NOT NULL)
    )
);

INSERT INTO booking_settings DEFAULT VALUES;
