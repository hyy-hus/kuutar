-- History of reservation status changes, for approval-time statistics. A trigger records
-- every change, so all code paths (create, approve, edit back to pending, cancel, round
-- allocation, Outlook import) are covered without touching them.
CREATE TABLE reservation_status_events (
    id BIGSERIAL PRIMARY KEY,
    reservation_id UUID NOT NULL REFERENCES reservations(id) ON DELETE CASCADE,
    -- NULL for the status a reservation was created with
    from_status reservation_status,
    to_status reservation_status NOT NULL,
    changed_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_reservation_status_events_reservation
    ON reservation_status_events (reservation_id, changed_at);
CREATE INDEX idx_reservation_status_events_changed_at
    ON reservation_status_events (changed_at);

CREATE FUNCTION record_reservation_status_event()
RETURNS trigger AS $$
BEGIN
    IF TG_OP = 'INSERT' THEN
        INSERT INTO reservation_status_events (reservation_id, from_status, to_status, changed_at)
        VALUES (NEW.id, NULL, NEW.status, COALESCE(NEW.created_at, now()));
    ELSIF OLD.status IS DISTINCT FROM NEW.status THEN
        INSERT INTO reservation_status_events (reservation_id, from_status, to_status, changed_at)
        VALUES (NEW.id, OLD.status, NEW.status, now());
    END IF;
    RETURN NULL;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER reservations_record_status_insert
AFTER INSERT ON reservations
FOR EACH ROW EXECUTE FUNCTION record_reservation_status_event();

CREATE TRIGGER reservations_record_status_update
AFTER UPDATE OF status ON reservations
FOR EACH ROW EXECUTE FUNCTION record_reservation_status_event();

-- Earlier history is unknown. Requests waiting now get their creation as the start of the
-- wait, so their approval time is measured once they are decided.
INSERT INTO reservation_status_events (reservation_id, from_status, to_status, changed_at)
SELECT id, NULL, 'pending', created_at
FROM reservations
WHERE status = 'pending' AND deleted_at IS NULL;
