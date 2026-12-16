-- GDPR erasure: when an account was anonymized. Its identifying details are overwritten for
-- good at that moment, and its bookings and answers remain under a placeholder name.
-- Additive only.
ALTER TABLE users ADD COLUMN IF NOT EXISTS anonymized_at TIMESTAMPTZ;
