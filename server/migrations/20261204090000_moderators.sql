-- Moderators (#34): users or groups who handle the reservations of given resources or whole
-- collections (approve, reject, notes, printing). Purely additive.

CREATE TABLE moderators (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    -- What is moderated: one resource, or every resource in a collection
    resource_id UUID REFERENCES resources (id) ON DELETE CASCADE,
    collection_id UUID REFERENCES collections (id) ON DELETE CASCADE,
    -- Who moderates: one user, or every member of a group
    user_id UUID REFERENCES users (id) ON DELETE CASCADE,
    group_id UUID REFERENCES groups (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT moderators_one_target CHECK (num_nonnulls(resource_id, collection_id) = 1),
    CONSTRAINT moderators_one_moderator CHECK (num_nonnulls(user_id, group_id) = 1)
);

CREATE UNIQUE INDEX moderators_unique ON moderators (
    COALESCE(resource_id, '00000000-0000-0000-0000-000000000000'),
    COALESCE(collection_id, '00000000-0000-0000-0000-000000000000'),
    COALESCE(user_id, '00000000-0000-0000-0000-000000000000'),
    COALESCE(group_id, '00000000-0000-0000-0000-000000000000')
);
CREATE INDEX idx_moderators_user ON moderators (user_id) WHERE user_id IS NOT NULL;
CREATE INDEX idx_moderators_group ON moderators (group_id) WHERE group_id IS NOT NULL;
