-- Retention: a booking's personal data is anonymized at the end of the calendar year after
-- it ended. Additive only; the marker keeps the daily run from touching a booking twice.
ALTER TABLE reservations ADD COLUMN IF NOT EXISTS anonymized_at TIMESTAMPTZ;
