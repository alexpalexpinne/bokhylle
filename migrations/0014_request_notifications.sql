-- Two people can ask for the same book. A decision affects only the
-- notifications attached to the particular request that was acted on.
ALTER TABLE notifications ADD COLUMN request_id INTEGER
    REFERENCES book_requests(id) ON DELETE CASCADE;
CREATE INDEX notifications_request_idx ON notifications(request_id) WHERE request_id IS NOT NULL;

-- Existing demo pairs have a unique visitor suffix. Other historical alerts
-- don't carry a reliable requester identity and must remain independent.
UPDATE notifications AS n
SET request_id = (
    SELECT r.id FROM book_requests r
    JOIN users child ON child.id = r.user_id
    JOIN users adult ON adult.id = n.user_id
    WHERE r.book_id = n.book_id AND r.created_at <= n.created_at
      AND adult.username GLOB 'demo_adult_*'
      AND child.username = 'demo_child_' || substr(adult.username, 12)
    ORDER BY r.created_at DESC, r.id DESC LIMIT 1
)
WHERE n.kind = 'request' AND n.body = 'Open notifications to approve or decline the sample request.';

UPDATE notifications AS n
SET read = 1, body = NULL,
    title = CASE r.status
        WHEN 'approved' THEN b.title || ' was added to the child’s shelf.'
        ELSE 'Request declined · ' || b.title END
FROM book_requests r JOIN books b ON b.id = r.book_id
WHERE n.request_id = r.id AND r.status IN ('approved', 'declined');

-- Older real alerts can refer to several readers. Keep their read state
-- and point to current information without suggesting another decision.
UPDATE notifications SET body = 'Open Requests for the current status.'
WHERE kind = 'request' AND request_id IS NULL AND body = 'Open Requests to approve or decline.';
