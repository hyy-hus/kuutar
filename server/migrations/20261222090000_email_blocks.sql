-- Addresses Kuutar stops emailing because the receiving server said they do not exist.
-- Sign-in codes are still sent. A block ends when the address is confirmed or changed by
-- its owner, removed by an admin, or an email to it is later delivered.
CREATE TABLE IF NOT EXISTS email_blocks (
    -- Stored in lowercase
    email TEXT PRIMARY KEY,
    -- mailbox_not_found: the receiving server said the address does not exist
    reason TEXT NOT NULL,
    -- The receiving server's reply
    details TEXT,
    blocked_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    source_log_id UUID REFERENCES email_log(id) ON DELETE SET NULL,
    -- Emails not sent because of the block
    skipped INTEGER NOT NULL DEFAULT 0,
    last_skipped_at TIMESTAMPTZ
);
