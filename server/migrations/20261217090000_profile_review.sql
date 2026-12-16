-- Yearly profile check (#35): users confirm their details when the last check is older than
-- the interval set by admins. Purely additive.

-- Existing users stay NULL, which counts as due, so everyone is asked once after the update.
-- New accounts start with a fresh check.
ALTER TABLE users ADD COLUMN profile_reviewed_at TIMESTAMPTZ;
ALTER TABLE users ALTER COLUMN profile_reviewed_at SET DEFAULT now();

-- Single-row table for system-wide profile settings; a NULL interval turns the check off
CREATE TABLE profile_settings (
    id BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (id),
    review_interval_days INTEGER DEFAULT 365
        CHECK (review_interval_days BETWEEN 1 AND 3650),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO profile_settings DEFAULT VALUES;
