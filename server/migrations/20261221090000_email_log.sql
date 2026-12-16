-- One row per recipient of every email Kuutar sends, and what the mail service later
-- reported about it. Rows are purged after 180 days.
CREATE TABLE IF NOT EXISTS email_log (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    -- Template key, 'sign_in_code' or 'template_test'
    kind TEXT NOT NULL,
    -- Stored in lowercase
    recipient TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('to', 'cc')),
    subject TEXT NOT NULL,
    user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    reservation_id UUID REFERENCES reservations(id) ON DELETE SET NULL,
    sent_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- The mail service's id for the message, when its SMTP reply names one
    tem_message_id TEXT,
    -- accepted: taken by the mail service, outcome not known yet
    status TEXT NOT NULL DEFAULT 'accepted'
        CHECK (status IN ('accepted', 'delivered', 'failed', 'unknown')),
    delivered_at TIMESTAMPTZ,
    -- The last delivery attempt's reply, or the SMTP error
    details TEXT,
    checked_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS email_log_sent ON email_log (sent_at DESC);
CREATE INDEX IF NOT EXISTS email_log_pending ON email_log (sent_at) WHERE status = 'accepted';
CREATE INDEX IF NOT EXISTS email_log_recipient ON email_log (recipient);

-- When delivery statuses were last fetched from the mail service
CREATE TABLE IF NOT EXISTS email_sync_state (
    id BOOLEAN PRIMARY KEY DEFAULT true CHECK (id),
    synced_at TIMESTAMPTZ,
    last_error TEXT
);
INSERT INTO email_sync_state (id) VALUES (true) ON CONFLICT DO NOTHING;
