-- Personal calendar feeds (#31): a secret link a calendar app subscribes to, listing the
-- user's own bookings. One per user, created on first use. The token is kept as-is so the
-- link can be shown again; resetting replaces it. Purely additive.
CREATE TABLE calendar_feeds (
    user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    token TEXT NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_fetched_at TIMESTAMPTZ
);
