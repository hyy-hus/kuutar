-- Optional emails a user can turn off. Booking status emails, the welcome email and sign-in
-- codes are always sent.
ALTER TABLE users
    ADD COLUMN IF NOT EXISTS email_reminders BOOLEAN NOT NULL DEFAULT true,
    ADD COLUMN IF NOT EXISTS email_feedback_requests BOOLEAN NOT NULL DEFAULT true,
    ADD COLUMN IF NOT EXISTS email_contact_copies BOOLEAN NOT NULL DEFAULT true;
