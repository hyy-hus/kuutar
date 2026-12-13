-- Post-reservation feedback: after a booking has ended, its owner is asked how it went on the
-- front page and, the next morning, by email. One row per booking (a reservation's occurrences
-- that share a start time, one per resource); it is a request until answered or dismissed.
-- Purely additive, and off until an admin switches it on.

ALTER TABLE feedback_settings
    ADD COLUMN reservation_feedback_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    -- When it was last switched on; bookings that ended before this are never asked about
    ADD COLUMN reservation_feedback_started_at TIMESTAMPTZ,
    ADD CONSTRAINT feedback_settings_reservation_feedback_started
        CHECK (NOT reservation_feedback_enabled OR reservation_feedback_started_at IS NOT NULL);

CREATE TABLE reservation_feedback (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    reservation_id UUID NOT NULL REFERENCES reservations(id) ON DELETE CASCADE,
    start_time TIMESTAMPTZ NOT NULL,
    end_time TIMESTAMPTZ NOT NULL,
    -- The reservation's owner when the request was made
    user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    emailed_at TIMESTAMPTZ,
    answered_at TIMESTAMPTZ,
    dismissed_at TIMESTAMPTZ,
    rating SMALLINT,
    attendee_count INTEGER,
    had_issues BOOLEAN,
    issue_description TEXT,
    -- Which of the booking's resources the issues were with; empty when not said
    issue_resource_ids UUID[] NOT NULL DEFAULT '{}',
    had_damage BOOLEAN,
    damage_description TEXT,
    comments TEXT,
    handled_at TIMESTAMPTZ,
    handled_by UUID REFERENCES users(id) ON DELETE SET NULL,
    admin_notes TEXT,
    CONSTRAINT reservation_feedback_booking UNIQUE (reservation_id, start_time),
    CONSTRAINT reservation_feedback_time_order CHECK (start_time < end_time),
    CONSTRAINT reservation_feedback_rating CHECK (rating BETWEEN 1 AND 5),
    -- An answer always has a rating; a request never does
    CONSTRAINT reservation_feedback_answered CHECK ((answered_at IS NOT NULL) = (rating IS NOT NULL)),
    CONSTRAINT reservation_feedback_not_both CHECK (answered_at IS NULL OR dismissed_at IS NULL),
    CONSTRAINT reservation_feedback_attendees CHECK (attendee_count BETWEEN 0 AND 100000),
    CONSTRAINT reservation_feedback_issue_length CHECK (length(issue_description) <= 5000),
    CONSTRAINT reservation_feedback_damage_length CHECK (length(damage_description) <= 5000),
    CONSTRAINT reservation_feedback_comments_length CHECK (length(comments) <= 5000)
);

-- A user's open requests, for the front page
CREATE INDEX reservation_feedback_open_requests ON reservation_feedback (user_id, end_time DESC)
    WHERE answered_at IS NULL AND dismissed_at IS NULL;
-- Answers, newest first, for the staff list
CREATE INDEX reservation_feedback_answers ON reservation_feedback (answered_at DESC)
    WHERE answered_at IS NOT NULL;
-- Unhandled answers, for the badge
CREATE INDEX reservation_feedback_unhandled ON reservation_feedback (reservation_id)
    WHERE answered_at IS NOT NULL AND handled_at IS NULL;

-- The request email
ALTER TABLE email_templates DROP CONSTRAINT email_templates_key_check;
ALTER TABLE email_templates ADD CONSTRAINT email_templates_key_check
    CHECK (key IN ('reservation_created', 'reservation_confirmed', 'reservation_cancelled',
                   'user_welcome', 'reservation_feedback_request'));
