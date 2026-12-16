-- Audit log (#32): who changed what, signed in, acted as someone or read personal data.
-- Written by a middleware after each recorded request; kept for a year (purged daily).
-- User ids have no foreign keys on purpose, so a removed user's history stays readable.
-- Purely additive.
CREATE TABLE audit_events (
    id BIGSERIAL PRIMARY KEY,
    at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Who: the signed-in user, or for sign-ins the account signed in to
    actor_id UUID,
    -- The admin behind the session when acting as the user
    impersonator_id UUID,
    session_id UUID,
    method TEXT NOT NULL,
    -- The matched route pattern, e.g. /reservations/{id}/cancel
    route TEXT NOT NULL,
    -- What: the route's first segment and the first path parameter, or a created record's id
    target_type TEXT,
    target_id TEXT,
    status SMALLINT NOT NULL,
    ip TEXT,
    user_agent TEXT,
    -- Names of the fields sent, never their values
    fields TEXT[] NOT NULL DEFAULT '{}'
);

CREATE INDEX idx_audit_events_at ON audit_events (at);
CREATE INDEX idx_audit_events_actor ON audit_events (actor_id, at);
CREATE INDEX idx_audit_events_target ON audit_events (target_type, target_id, at);
