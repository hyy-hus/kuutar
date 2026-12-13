-- Bug reports: anyone, guests included, can tell the admins that something went wrong.
-- The client attaches context (page, versions, recent failed requests) as opaque JSON.
-- `handled_*` and `admin_notes` are the "mark done" columns shared by every feedback table.

CREATE TABLE bug_reports (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    -- NULL for guests; kept when the user is deleted so the report stays readable
    user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    message TEXT NOT NULL,
    wants_reply BOOLEAN NOT NULL DEFAULT FALSE,
    reply_email TEXT,
    context JSONB NOT NULL DEFAULT '{}',
    user_agent TEXT,
    -- Admin who filed the report while impersonating `user_id`
    impersonator_id UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    handled_at TIMESTAMPTZ,
    handled_by UUID REFERENCES users(id) ON DELETE SET NULL,
    admin_notes TEXT,
    CONSTRAINT bug_reports_message_length CHECK (char_length(message) BETWEEN 1 AND 5000),
    CONSTRAINT bug_reports_reply_email CHECK (NOT wants_reply OR reply_email IS NOT NULL)
);

CREATE INDEX idx_bug_reports_created_at ON bug_reports (created_at DESC);
CREATE INDEX idx_bug_reports_open ON bug_reports (created_at DESC) WHERE handled_at IS NULL;
CREATE INDEX idx_bug_reports_user_id ON bug_reports (user_id);
