-- Inactive accounts are anonymized after three years without signing in (privacy notice,
-- section 6), with one warning email 30 days before.
-- last_seen_at: the last sign-in or token refresh, at day precision; a new account counts from
-- its creation. Existing accounts start from this migration, so nobody is affected for three
-- years. inactivity_warned_at: when the warning went out; cleared when the user signs in.
-- Purely additive.

ALTER TABLE users
    ADD COLUMN IF NOT EXISTS last_seen_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    ADD COLUMN IF NOT EXISTS inactivity_warned_at TIMESTAMPTZ;

-- The inactivity warning email
ALTER TABLE email_templates DROP CONSTRAINT email_templates_key_check;
ALTER TABLE email_templates ADD CONSTRAINT email_templates_key_check
    CHECK (key IN ('reservation_created', 'reservation_confirmed', 'reservation_cancelled',
                   'user_welcome', 'reservation_feedback_request', 'reservation_reminder',
                   'account_inactivity_warning'));
