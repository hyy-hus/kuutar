-- Satisfaction survey: every user who has had a booking is asked to rate Kuutar 1–5, at a
-- random moment of their own within `survey_spread_days` of the survey being switched on, and
-- again once the cooldown has passed. Purely additive, and off until an admin switches it on.

-- Single-row table for feedback settings, like booking_settings
CREATE TABLE feedback_settings (
    id BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (id),
    survey_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    -- When the survey was last switched on; each user's first prompt falls within the spread
    survey_started_at TIMESTAMPTZ,
    -- Days over which the first prompts are spread; 0 asks everyone at once
    survey_spread_days SMALLINT NOT NULL DEFAULT 30,
    -- Days after an answer or a dismissal before the same user can be asked again
    survey_cooldown_days SMALLINT NOT NULL DEFAULT 90,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT feedback_settings_survey_spread CHECK (survey_spread_days BETWEEN 0 AND 365),
    CONSTRAINT feedback_settings_survey_started CHECK (NOT survey_enabled OR survey_started_at IS NOT NULL),
    CONSTRAINT feedback_settings_survey_cooldown CHECK (survey_cooldown_days BETWEEN 1 AND 730)
);

INSERT INTO feedback_settings DEFAULT VALUES;

CREATE TABLE survey_responses (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    -- Kept (as NULL) when the user is deleted, so the ratings still count
    user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    -- 'dismissed': closed the prompt without answering; starts the cooldown all the same
    outcome TEXT NOT NULL,
    rating SMALLINT,
    feedback TEXT,
    suggestions TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- "Handled" means an admin has read the written feedback
    handled_at TIMESTAMPTZ,
    handled_by UUID REFERENCES users(id) ON DELETE SET NULL,
    admin_notes TEXT,
    CONSTRAINT survey_responses_outcome CHECK (outcome IN ('answered', 'dismissed')),
    CONSTRAINT survey_responses_rating CHECK (rating BETWEEN 1 AND 5),
    CONSTRAINT survey_responses_rating_when_answered CHECK ((outcome = 'answered') = (rating IS NOT NULL)),
    CONSTRAINT survey_responses_text_length CHECK (
        char_length(feedback) <= 5000 AND char_length(suggestions) <= 5000
    )
);

CREATE INDEX idx_survey_responses_user ON survey_responses (user_id, created_at DESC);
CREATE INDEX idx_survey_responses_created_at ON survey_responses (created_at DESC);
