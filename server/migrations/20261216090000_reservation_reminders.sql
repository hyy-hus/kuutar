-- Reminder emails (#101): the booker gets an email about 24 hours before each booking.
-- Switched on and off system-wide; a resource can follow that ('default') or override it.
-- Purely additive, and off until an admin switches it on.

ALTER TABLE booking_settings
    ADD COLUMN reminders_enabled BOOLEAN NOT NULL DEFAULT FALSE;

ALTER TABLE resources
    ADD COLUMN reminders TEXT NOT NULL DEFAULT 'default',
    ADD CONSTRAINT resources_reminders_check CHECK (reminders IN ('default', 'on', 'off'));

-- One row per reminded booking (a reservation's occurrences that share a start time), so a
-- booking is never reminded twice. Written before the email is sent.
CREATE TABLE reservation_reminders (
    reservation_id UUID NOT NULL REFERENCES reservations(id) ON DELETE CASCADE,
    start_time TIMESTAMPTZ NOT NULL,
    user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    sent_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (reservation_id, start_time)
);

-- The reminder email
ALTER TABLE email_templates DROP CONSTRAINT email_templates_key_check;
ALTER TABLE email_templates ADD CONSTRAINT email_templates_key_check
    CHECK (key IN ('reservation_created', 'reservation_confirmed', 'reservation_cancelled',
                   'user_welcome', 'reservation_feedback_request', 'reservation_reminder'));
