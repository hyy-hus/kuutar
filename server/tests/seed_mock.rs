use chrono::NaiveDate;
use kuutar::seed::mock::{self, MockOptions, Size};
use sqlx::PgPool;

fn opts(size: Size) -> MockOptions {
    MockOptions {
        seed: 7,
        size,
        anchor: NaiveDate::from_ymd_opt(2026, 11, 11).unwrap(),
        password_hash: "dummy_hash".to_string(),
    }
}

#[sqlx::test]
async fn mock_seed_is_valid_synthetic_and_resettable(pool: PgPool) {
    let s = mock::seed(&pool, &opts(Size::Small)).await.unwrap();
    assert!(s.users >= 20 && s.reservations >= 30 && s.rounds == 3);

    // Only synthetic addresses (the retention placeholder's is `.invalid`, never deliverable).
    let real: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM users WHERE email NOT LIKE '%@example.test' AND id <> $1",
    )
    .bind(kuutar::domains::privacy::retention::PLACEHOLDER_USER_ID)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(real, 0);

    // Profile checks (#35): the dev accounts are up to date, some others never checked theirs
    // and some checked it over a year before the seed day (the dev accounts' check)
    let (dev_due, never, overdue): (i64, i64, i64) = sqlx::query_as(
        "WITH seeded AS (SELECT MAX(profile_reviewed_at) AS day FROM users) \
         SELECT \
            COUNT(*) FILTER (WHERE email IN ('admin@example.test', 'user@example.test') \
                AND (profile_reviewed_at IS NULL OR profile_reviewed_at < seeded.day)), \
            COUNT(*) FILTER (WHERE profile_reviewed_at IS NULL), \
            COUNT(*) FILTER (WHERE profile_reviewed_at < seeded.day - INTERVAL '365 days') \
         FROM users, seeded",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(dev_due, 0, "a dev account has to check its profile");
    assert!(never >= 1, "no user who never checked their profile");
    assert!(overdue >= 1, "no user with an overdue profile check");

    // Calendar feeds (#31): the dev user has one, and every token is unique
    let (feeds, tokens, dev_feed): (i64, i64, i64) = sqlx::query_as(
        "SELECT COUNT(*), COUNT(DISTINCT token), \
            COUNT(*) FILTER (WHERE user_id = (SELECT id FROM users WHERE email = 'user@example.test')) \
         FROM calendar_feeds",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(feeds >= 2, "too few calendar feeds");
    assert_eq!(tokens, feeds, "calendar feed tokens repeat");
    assert_eq!(dev_feed, 1, "the dev user has no calendar feed");

    // Audit log (#32): some events, none past the retention, a failed sign-in and an
    // impersonated change
    let (events, too_old, failed, impersonated): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT COUNT(*), COUNT(*) FILTER (WHERE at < now() - interval '365 days'), \
            COUNT(*) FILTER (WHERE status >= 400), \
            COUNT(*) FILTER (WHERE impersonator_id IS NOT NULL) \
         FROM audit_events WHERE ip LIKE '192.0.2.%'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(events >= 30, "too few audit events");
    assert_eq!(too_old, 0, "audit events older than the retention");
    assert!(failed >= 1 && impersonated >= 1);

    // Email log: every status, copies to contacts, a dead address and a slow domain, all to
    // mock addresses and within the retention
    let (statuses, copies, dead, slow, outside): (i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT COUNT(DISTINCT status), COUNT(*) FILTER (WHERE role = 'cc'), \
            COUNT(*) FILTER (WHERE status = 'failed'), \
            COUNT(*) FILTER (WHERE delivered_at - sent_at > interval '10 minutes'), \
            COUNT(*) FILTER (WHERE recipient NOT LIKE '%example.test' \
                             OR sent_at < now() - interval '180 days') \
         FROM email_log",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(statuses, 4, "not every email status is present");
    assert!(copies >= 5 && dead >= 1 && slow >= 3);
    assert_eq!(outside, 0, "real or expired addresses in the email log");
    // Blocked addresses: one contact-only address and one member's own address
    let (blocks, members): (i64, i64) = sqlx::query_as(
        "SELECT COUNT(*), COUNT(u.id) FROM email_blocks b LEFT JOIN users u ON u.email = b.email \
         WHERE b.email LIKE '%example.test'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(blocks >= 2 && members >= 1, "blocked addresses missing");

    // Email preferences: each one turned off by someone, never by the dev login accounts
    let (reminders, feedback, copies, logins): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT COUNT(*) FILTER (WHERE NOT email_reminders), \
            COUNT(*) FILTER (WHERE NOT email_feedback_requests), \
            COUNT(*) FILTER (WHERE NOT email_contact_copies), \
            COUNT(*) FILTER (WHERE email IN ('admin@example.test', 'user@example.test') \
                AND NOT (email_reminders AND email_feedback_requests AND email_contact_copies)) \
         FROM users",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(
        reminders >= 1 && feedback >= 1 && copies >= 1,
        "no preferences turned off"
    );
    assert_eq!(logins, 0);

    // All statuses and a recurring, an outlook and a round reservation are present.
    for status in ["pending", "confirmed", "cancelled"] {
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM reservations WHERE status = $1::text::reservation_status",
        )
        .bind(status)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(n > 0, "no {status} reservations");
    }
    let recurring: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM reservations WHERE rrule IS NOT NULL")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(recurring > 0);
    // Single dates split off a series (#38): the series excludes them, and they are kept as
    // reservations of their own with the series' creation time
    let split_off: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM reservations d JOIN reservations s \
            ON s.user_id = d.user_id AND s.created_at = d.created_at AND s.id <> d.id \
         WHERE d.rrule IS NULL AND s.rrule LIKE '%EXDATE%'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(split_off >= 1, "no split-off dates");

    // Confirmed reservations never overlap on the same resource.
    let clashes: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM occurrences a JOIN reservations ra ON ra.id = a.reservation_id \
         JOIN occurrences b ON b.resource_id = a.resource_id AND b.id > a.id \
         JOIN reservations rb ON rb.id = b.reservation_id \
         WHERE ra.status = 'confirmed' AND rb.status = 'confirmed' \
         AND a.start_time < b.end_time AND a.end_time > b.start_time",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(clashes, 0);

    // Status history: every reservation's latest event is its status, and some requests waited
    // before they were approved, rejected or withdrawn (the approval-time statistics).
    let (mismatched, decided): (i64, i64) = sqlx::query_as(
        "SELECT \
           COUNT(*) FILTER (WHERE r.status IS DISTINCT FROM ( \
             SELECT ev.to_status FROM reservation_status_events ev \
             WHERE ev.reservation_id = r.id ORDER BY ev.changed_at DESC, ev.id DESC LIMIT 1)), \
           (SELECT COUNT(*) FROM reservation_status_events WHERE from_status = 'pending') \
         FROM reservations r",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(mismatched, 0, "status history out of step");
    assert!(decided > 0, "no decided requests");

    // The schedule's print state: confirmed contracts of the coming week, some printed already
    let (printed, unprinted): (i64, i64) = sqlx::query_as(
        "SELECT COUNT(*) FILTER (WHERE r.contract_printed_at IS NOT NULL), \
                COUNT(*) FILTER (WHERE r.contract_printed_at IS NULL) \
         FROM reservations r \
         WHERE r.status = 'confirmed' AND EXISTS ( \
             SELECT 1 FROM occurrences o WHERE o.reservation_id = r.id \
             AND o.start_time >= '2026-11-11' AND o.start_time < '2026-11-18')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(
        printed > 0 && unprinted > 0,
        "printed {printed}, unprinted {unprinted}"
    );

    // A stepped default window, and resources with their own windows
    let default: String = sqlx::query_scalar("SELECT booking_window_type FROM booking_settings")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(default, "steps");
    let overrides: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM resources WHERE booking_window_type IN ('rolling', 'none', 'until')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(overrides, 3);

    // A moderator user for a collection, and a group for one resource
    let (by_user, by_group): (i64, i64) = sqlx::query_as(
        "SELECT COUNT(*) FILTER (WHERE m.collection_id IS NOT NULL AND u.email = 'moderator@example.test'), \
                COUNT(*) FILTER (WHERE m.resource_id IS NOT NULL AND m.group_id IS NOT NULL) \
         FROM moderators m LEFT JOIN users u ON u.id = m.user_id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((by_user, by_group), (1, 1));

    // Users in several groups, and one in none
    let (multi, none): (i64, i64) = sqlx::query_as(
        "SELECT COUNT(*) FILTER (WHERE n > 1), COUNT(*) FILTER (WHERE n = 0) FROM ( \
             SELECT (SELECT COUNT(*) FROM user_groups ug WHERE ug.user_id = u.id) AS n \
             FROM users u WHERE u.email LIKE '%@example.test') c",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(multi > 0, "no user in several groups");
    assert_eq!(none, 1);

    // Person data search (GDPR): a removed account that still has bookings, and bookings
    // whose contact is another account's person
    let (removed_with_bookings, contact_of_other): (i64, i64) = sqlx::query_as(
        "SELECT \
           (SELECT COUNT(*) FROM users u WHERE u.deleted_at IS NOT NULL AND u.id <> $1 \
              AND EXISTS (SELECT 1 FROM reservations r WHERE r.user_id = u.id)), \
           (SELECT COUNT(*) FROM reservations r JOIN users o \
              ON LOWER(o.email) = LOWER(r.contact_email) AND o.id <> r.user_id)",
    )
    .bind(kuutar::domains::privacy::retention::PLACEHOLDER_USER_ID)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(removed_with_bookings, 2); // one removed, one anonymized

    // One anonymized account: past bookings and answers kept, nothing that identifies it
    let (anonymized, history, leftovers): (i64, i64, i64) = sqlx::query_as(
        "WITH a AS (SELECT id FROM users WHERE anonymized_at IS NOT NULL AND id <> $1) SELECT \
           (SELECT COUNT(*) FROM a), \
           (SELECT COUNT(*) FROM reservation_feedback WHERE user_id IN (SELECT id FROM a) \
              AND answered_at IS NOT NULL), \
           (SELECT COUNT(*) FROM users WHERE id IN (SELECT id FROM a) \
              AND (deleted_at IS NULL OR name NOT LIKE 'Poistettu käyttäjä %' \
                   OR num_nonnulls(default_contact_person, default_contact_email, \
                                   default_contact_phone) > 0)) \
           + (SELECT COUNT(*) FROM reservations WHERE user_id IN (SELECT id FROM a) \
              AND num_nonnulls(contact_person, contact_email, contact_phone, \
                               message_to_admins) > 0) \
           + (SELECT COUNT(*) FROM refresh_tokens WHERE user_id IN (SELECT id FROM a)) \
           + (SELECT COUNT(*) FROM calendar_feeds WHERE user_id IN (SELECT id FROM a)) \
           + (SELECT COUNT(*) FROM occurrences o JOIN reservations r ON r.id = o.reservation_id \
              WHERE r.user_id IN (SELECT id FROM a) AND r.status <> 'cancelled' \
                AND r.source = 'kuutar' AND o.start_time > now())",
    )
    .bind(kuutar::domains::privacy::retention::PLACEHOLDER_USER_ID)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(anonymized, 1);
    assert!(
        history >= 1,
        "the anonymized account has no answered feedback"
    );
    assert_eq!(
        leftovers, 0,
        "the anonymized account still has identifying data"
    );
    assert!(
        contact_of_other >= 1,
        "no booking with another account as its contact"
    );

    // Bookings past the retention period are anonymized under the shared placeholder, and
    // nothing past it is left as it was
    let (retained, overdue): (i64, i64) = sqlx::query_as(
        "SELECT \
           COUNT(*) FILTER (WHERE r.user_id = $1 AND r.title = $2 AND r.anonymized_at IS NOT NULL \
                            AND r.contact_person IS NULL AND r.contact_email IS NULL), \
           COUNT(*) FILTER (WHERE r.anonymized_at IS NULL AND o.last_end < \
                            TIMESTAMPTZ '2025-01-01 00:00 Europe/Helsinki') \
         FROM reservations r \
         JOIN (SELECT reservation_id, MAX(end_time) AS last_end FROM occurrences \
               GROUP BY reservation_id) o ON o.reservation_id = r.id",
    )
    .bind(kuutar::domains::privacy::retention::PLACEHOLDER_USER_ID)
    .bind(kuutar::domains::privacy::retention::ANONYMIZED_TITLE)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(retained, 3, "anonymized old bookings missing");
    assert_eq!(overdue, 0, "bookings past retention were left as they were");

    // Inactive accounts (privacy notice, section 6): one was warned and one is about to be,
    // nobody is overdue, and nobody signed in before their account existed
    let (warned, nearly, before_created): (i64, i64, i64) = sqlx::query_as(
        "SELECT \
           COUNT(*) FILTER (WHERE inactivity_warned_at IS NOT NULL), \
           COUNT(*) FILTER (WHERE inactivity_warned_at IS NULL \
                            AND last_seen_at < TIMESTAMPTZ '2024-06-01 00:00 Europe/Helsinki'), \
           COUNT(*) FILTER (WHERE last_seen_at < created_at) \
         FROM users WHERE anonymized_at IS NULL",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((warned, nearly, before_created), (1, 1, 0));
    let now = "2026-11-11T12:00:00Z".parse().unwrap();
    assert_eq!(
        kuutar::domains::privacy::inactivity::anonymize_inactive(&pool, now)
            .await
            .unwrap(),
        0,
        "an inactive account is already past its time"
    );

    // News covers every visibility level, a draft, a scheduled item and both highlight states,
    // and the dev user has unread news.
    assert_eq!(s.news, 12);
    // Bug reports: some open, some handled, some from guests
    assert_eq!(s.bug_reports, 12);
    let (open, guests): (i64, i64) = sqlx::query_as(
        "SELECT COUNT(*) FILTER (WHERE handled_at IS NULL), COUNT(*) FILTER (WHERE user_id IS NULL) \
         FROM bug_reports",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(
        open > 0 && open < 12,
        "bug reports should be partly handled"
    );
    assert!(guests > 0, "no guest bug reports");
    // Survey: answers with and without text, and dismissals; none from the dev user
    assert_eq!(s.survey_responses, 12);
    let (answered, dismissed, with_text, dev): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT COUNT(*) FILTER (WHERE outcome = 'answered'), \
                COUNT(*) FILTER (WHERE outcome = 'dismissed'), \
                COUNT(*) FILTER (WHERE feedback IS NOT NULL OR suggestions IS NOT NULL), \
                COUNT(*) FILTER (WHERE user_id = (SELECT id FROM users WHERE email = 'user@example.test')) \
         FROM survey_responses",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(answered > 0 && dismissed > 0 && with_text > 0);
    assert_eq!(dev, 0, "the dev user should still be askable");
    // Booking feedback: answers with problems, handled ones, dismissals, and open requests for
    // the dev user; every row is about a booking that exists
    assert!(s.reservation_feedback > 2);
    assert!(
        s.reminders > 0,
        "some recent bookings should have been reminded"
    );
    // Bookings are dated to their reservation, so upcoming ones can be reminded
    let late: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM occurrences o JOIN reservations r ON r.id = o.reservation_id \
         WHERE o.created_at > r.created_at",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(late, 0);
    let (problems, handled, dismissed, dev_open, orphans): (i64, i64, i64, i64, i64) =
        sqlx::query_as(
            "SELECT COUNT(*) FILTER (WHERE had_issues OR had_damage), \
                    COUNT(*) FILTER (WHERE handled_at IS NOT NULL), \
                    COUNT(*) FILTER (WHERE dismissed_at IS NOT NULL), \
                    COUNT(*) FILTER (WHERE answered_at IS NULL AND dismissed_at IS NULL \
                        AND user_id = (SELECT id FROM users WHERE email = 'user@example.test')), \
                    COUNT(*) FILTER (WHERE NOT EXISTS (SELECT 1 FROM occurrences o \
                        WHERE o.reservation_id = f.reservation_id AND o.start_time = f.start_time)) \
             FROM reservation_feedback f",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(
        problems > 0 && handled > 0 && dismissed > 0,
        "{problems} {handled} {dismissed}"
    );
    assert_eq!(dev_open, 2, "the dev user should have open requests");
    // ...and a history of their own: answered, skipped, never asked, and bookings ahead
    let (dev_answered, dev_dismissed, dev_not_asked, dev_upcoming): (i64, i64, i64, i64) =
        sqlx::query_as(
            "WITH b AS (SELECT o.reservation_id, o.start_time, max(o.end_time) AS end_time \
                        FROM occurrences o JOIN reservations r ON r.id = o.reservation_id \
                        JOIN users u ON u.id = r.user_id AND u.email = 'user@example.test' \
                        GROUP BY o.reservation_id, o.start_time) \
             SELECT COUNT(*) FILTER (WHERE f.answered_at IS NOT NULL), \
                    COUNT(*) FILTER (WHERE f.dismissed_at IS NOT NULL), \
                    COUNT(*) FILTER (WHERE f.id IS NULL AND b.end_time < TIMESTAMPTZ '2026-11-11 12:00 Europe/Helsinki'), \
                    COUNT(*) FILTER (WHERE b.start_time > TIMESTAMPTZ '2026-11-11 12:00 Europe/Helsinki') \
             FROM b LEFT JOIN reservation_feedback f \
                 ON f.reservation_id = b.reservation_id AND f.start_time = b.start_time",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(dev_answered >= 2 && dev_dismissed >= 1 && dev_not_asked >= 1 && dev_upcoming >= 1);
    assert_eq!(orphans, 0);
    for visibility in ["public", "users", "groups"] {
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM news WHERE visibility = $1::text::news_visibility",
        )
        .bind(visibility)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(n > 0, "no {visibility} news");
    }
    // Relative to the anchor day, not NOW(), so the test does not age
    let (drafts, scheduled, current, expired): (i64, i64, i64, i64) = sqlx::query_as(
        "WITH a AS (SELECT TIMESTAMPTZ '2026-11-11 12:00 Europe/Helsinki' AS t) \
         SELECT COUNT(*) FILTER (WHERE published_at IS NULL), \
                COUNT(*) FILTER (WHERE published_at > a.t), \
                COUNT(*) FILTER (WHERE highlighted AND (highlight_until IS NULL OR highlight_until > a.t)), \
                COUNT(*) FILTER (WHERE highlighted AND highlight_until <= a.t) \
         FROM news, a",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(drafts > 0 && scheduled > 0 && current > 0 && expired > 0);
    let unread: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM news n JOIN users u ON u.email = $1 \
         WHERE n.published_at <= TIMESTAMPTZ '2026-11-11 12:00 Europe/Helsinki' AND n.visibility IN ('public', 'users') \
         AND NOT EXISTS (SELECT 1 FROM news_reads r WHERE r.news_id = n.id AND r.user_id = u.id)",
    )
    .bind(mock::USER_EMAIL)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(unread > 0, "dev user should have unread news");

    // Seeding twice without reset is refused; reset removes everything it created.
    assert!(mock::seed(&pool, &opts(Size::Small)).await.is_err());
    mock::reset(&pool).await.unwrap();
    for table in [
        "users",
        "reservations",
        "reservation_status_events",
        "occurrences",
        "resources",
        "collections",
        "reservation_rounds",
        "news",
        "bug_reports",
        "survey_responses",
        "reservation_feedback",
        "reservation_reminders",
    ] {
        let n: i64 =
            sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM {table}")))
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(n, 0, "{table} not empty after reset");
    }
    let default: String = sqlx::query_scalar("SELECT booking_window_type FROM booking_settings")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(default, "none", "default window not reset");
    let reminders: bool = sqlx::query_scalar("SELECT reminders_enabled FROM booking_settings")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!reminders, "reminders not switched back off");
    // And it can be seeded again deterministically.
    let again = mock::seed(&pool, &opts(Size::Small)).await.unwrap();
    assert_eq!(again.reservations, s.reservations);
}
