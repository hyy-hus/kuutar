-- Groups become tags: a user can belong to any number of groups. Additive: every current
-- membership is copied into user_groups, and users.group_id is kept with its data but no
-- longer written or read by the application.

CREATE TABLE user_groups (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    group_id UUID NOT NULL REFERENCES groups (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, group_id)
);
CREATE INDEX idx_user_groups_group ON user_groups (group_id);

INSERT INTO user_groups (user_id, group_id)
SELECT id, group_id FROM users WHERE group_id IS NOT NULL;

-- New users have no legacy group. Deleting a group must not delete its users through the
-- legacy column (it used ON DELETE CASCADE); their memberships go with user_groups instead.
ALTER TABLE users ALTER COLUMN group_id DROP NOT NULL;
ALTER TABLE users DROP CONSTRAINT users_group_id_fkey;
ALTER TABLE users ADD CONSTRAINT users_group_id_fkey
    FOREIGN KEY (group_id) REFERENCES groups (id) ON DELETE SET NULL;
COMMENT ON COLUMN users.group_id IS
    'Legacy: copied into user_groups by 20261204120000; not read by the application';
