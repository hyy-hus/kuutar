//! Feedback figures for the admin part of the stats page: bug reports, the satisfaction survey
//! and post-reservation feedback. Bug reports and survey answers count by when they were given
//! and ignore the resource filter; booking feedback counts by when the booking ended and follows
//! the filter (a booking matches when any of its resources is selected).

use sqlx::PgPool;
use uuid::Uuid;

use super::models::{
    BookingFeedbackStats, BugReportStats, FeedbackStats, FeedbackTrendPoint, Period,
    ResourceFeedbackStat, SurveyStats,
};
use crate::errors::AppError;

pub async fn feedback_stats(pool: &PgPool, period: &Period) -> Result<FeedbackStats, AppError> {
    let ids = period.resource_ids.as_deref();

    let settings =
        sqlx::query!("SELECT survey_enabled, reservation_feedback_enabled FROM feedback_settings")
            .fetch_optional(pool)
            .await?;

    let bugs = sqlx::query!(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE created_at >= $1 AND created_at < $2) AS "received!",
            COUNT(*) FILTER (WHERE created_at >= $1 AND created_at < $2
                               AND user_id IS NULL) AS "from_guests!",
            COUNT(*) FILTER (WHERE created_at >= $1 AND created_at < $2
                               AND wants_reply) AS "wants_reply!",
            COUNT(*) FILTER (WHERE created_at >= $1 AND created_at < $2
                               AND handled_at IS NOT NULL) AS "handled!",
            (percentile_cont(0.5) WITHIN GROUP (
                ORDER BY EXTRACT(EPOCH FROM handled_at - created_at) / 3600)
                FILTER (WHERE created_at >= $1 AND created_at < $2
                          AND handled_at IS NOT NULL))::float8 AS median_handling_hours,
            COUNT(*) FILTER (WHERE handled_at IS NULL) AS "open_now!"
        FROM bug_reports
        "#,
        period.from,
        period.to
    )
    .fetch_one(pool)
    .await?;

    let survey = sqlx::query!(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE created_at >= $1 AND created_at < $2
                               AND outcome = 'answered') AS "answered!",
            COUNT(*) FILTER (WHERE created_at >= $1 AND created_at < $2
                               AND outcome = 'dismissed') AS "dismissed!",
            (AVG(rating) FILTER (WHERE created_at >= $1 AND created_at < $2))::float8
                AS average_rating,
            ARRAY[
                COUNT(*) FILTER (WHERE created_at >= $1 AND created_at < $2 AND rating = 1),
                COUNT(*) FILTER (WHERE created_at >= $1 AND created_at < $2 AND rating = 2),
                COUNT(*) FILTER (WHERE created_at >= $1 AND created_at < $2 AND rating = 3),
                COUNT(*) FILTER (WHERE created_at >= $1 AND created_at < $2 AND rating = 4),
                COUNT(*) FILTER (WHERE created_at >= $1 AND created_at < $2 AND rating = 5)
            ] AS "distribution!",
            COUNT(*) FILTER (WHERE created_at >= $1 AND created_at < $2
                               AND outcome = 'answered'
                               AND (feedback IS NOT NULL OR suggestions IS NOT NULL))
                AS "with_text!",
            -- Same rule as the sidebar badge
            COUNT(*) FILTER (WHERE outcome = 'answered' AND handled_at IS NULL
                               AND (feedback IS NOT NULL OR suggestions IS NOT NULL))
                AS "unread_now!"
        FROM survey_responses
        "#,
        period.from,
        period.to
    )
    .fetch_one(pool)
    .await?;

    let bookings = sqlx::query!(
        r#"
        WITH fb AS (
            SELECT f.*
            FROM reservation_feedback f
            WHERE f.end_time >= $1 AND f.end_time < $2
              AND ($3::uuid[] IS NULL OR EXISTS (
                  SELECT 1 FROM occurrences o
                  WHERE o.reservation_id = f.reservation_id AND o.start_time = f.start_time
                    AND o.resource_id = ANY($3)))
        )
        SELECT
            COUNT(*) AS "requested!",
            COUNT(*) FILTER (WHERE answered_at IS NOT NULL) AS "answered!",
            COUNT(*) FILTER (WHERE dismissed_at IS NOT NULL) AS "dismissed!",
            AVG(rating)::float8 AS average_rating,
            ARRAY[
                COUNT(*) FILTER (WHERE rating = 1),
                COUNT(*) FILTER (WHERE rating = 2),
                COUNT(*) FILTER (WHERE rating = 3),
                COUNT(*) FILTER (WHERE rating = 4),
                COUNT(*) FILTER (WHERE rating = 5)
            ] AS "distribution!",
            COUNT(*) FILTER (WHERE had_issues IS TRUE) AS "with_issues!",
            COUNT(*) FILTER (WHERE had_damage IS TRUE) AS "with_damage!",
            COALESCE(SUM(attendee_count), 0)::int8 AS "attendees_total!",
            AVG(attendee_count)::float8 AS average_attendees,
            -- Same rule as the sidebar badge, regardless of period
            (SELECT COUNT(*) FROM reservation_feedback f
              WHERE f.answered_at IS NOT NULL AND f.handled_at IS NULL
                AND (f.had_issues IS TRUE OR f.had_damage IS TRUE OR f.comments IS NOT NULL)
                AND ($3::uuid[] IS NULL OR EXISTS (
                    SELECT 1 FROM occurrences o
                    WHERE o.reservation_id = f.reservation_id AND o.start_time = f.start_time
                      AND o.resource_id = ANY($3)))) AS "unhandled_now!"
        FROM fb
        "#,
        period.from,
        period.to,
        ids as Option<&[Uuid]>
    )
    .fetch_one(pool)
    .await?;

    let resources = sqlx::query!(
        r#"
        SELECT
            res.id AS "resource_id!",
            res.name AS "resource_name!",
            COUNT(*) AS "answers!",
            AVG(f.rating)::float8 AS average_rating,
            -- An issue without named resources is counted for every resource of the booking
            COUNT(*) FILTER (WHERE f.had_issues IS TRUE AND (
                cardinality(f.issue_resource_ids) = 0
                OR res.id = ANY(f.issue_resource_ids))) AS "issues!",
            COUNT(*) FILTER (WHERE f.had_damage IS TRUE) AS "damage!"
        FROM reservation_feedback f
        JOIN occurrences o
            ON o.reservation_id = f.reservation_id AND o.start_time = f.start_time
        JOIN resources res ON res.id = o.resource_id AND res.deleted_at IS NULL
        WHERE f.answered_at IS NOT NULL
          AND f.end_time >= $1 AND f.end_time < $2
          AND ($3::uuid[] IS NULL OR res.id = ANY($3))
        GROUP BY res.id, res.name
        ORDER BY COUNT(*) DESC, res.name
        "#,
        period.from,
        period.to,
        ids as Option<&[Uuid]>
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| ResourceFeedbackStat {
        resource_id: r.resource_id,
        resource_name: r.resource_name,
        answers: r.answers,
        average_rating: r.average_rating,
        issues: r.issues,
        damage: r.damage,
    })
    .collect();

    let trend = sqlx::query!(
        r#"
        WITH buckets AS (
            SELECT generate_series(
                date_trunc($4, $1::timestamptz AT TIME ZONE 'Europe/Helsinki'),
                ($2::timestamptz - interval '1 microsecond') AT TIME ZONE 'Europe/Helsinki',
                ('1 ' || $4)::interval
            ) AS b
        ),
        bugs AS (
            SELECT date_trunc($4, created_at AT TIME ZONE 'Europe/Helsinki') AS b, COUNT(*) AS c
            FROM bug_reports
            WHERE created_at >= $1 AND created_at < $2
            GROUP BY 1
        ),
        survey AS (
            SELECT date_trunc($4, created_at AT TIME ZONE 'Europe/Helsinki') AS b,
                   COUNT(*) AS c, AVG(rating) AS avg
            FROM survey_responses
            WHERE outcome = 'answered' AND created_at >= $1 AND created_at < $2
            GROUP BY 1
        ),
        booking AS (
            SELECT date_trunc($4, f.end_time AT TIME ZONE 'Europe/Helsinki') AS b,
                   COUNT(*) AS c, AVG(f.rating) AS avg
            FROM reservation_feedback f
            WHERE f.answered_at IS NOT NULL AND f.end_time >= $1 AND f.end_time < $2
              AND ($3::uuid[] IS NULL OR EXISTS (
                  SELECT 1 FROM occurrences o
                  WHERE o.reservation_id = f.reservation_id AND o.start_time = f.start_time
                    AND o.resource_id = ANY($3)))
            GROUP BY 1
        )
        SELECT
            to_char(buckets.b, 'YYYY-MM-DD') AS "start!",
            COALESCE(bugs.c, 0) AS "bug_reports!",
            COALESCE(survey.c, 0) AS "survey_answers!",
            survey.avg::float8 AS survey_average,
            COALESCE(booking.c, 0) AS "booking_answers!",
            booking.avg::float8 AS booking_average
        FROM buckets
        LEFT JOIN bugs ON bugs.b = buckets.b
        LEFT JOIN survey ON survey.b = buckets.b
        LEFT JOIN booking ON booking.b = buckets.b
        ORDER BY buckets.b
        "#,
        period.from,
        period.to,
        ids as Option<&[Uuid]>,
        period.bucket.unit()
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| FeedbackTrendPoint {
        start: r.start,
        bug_reports: r.bug_reports,
        survey_answers: r.survey_answers,
        survey_average: r.survey_average,
        booking_answers: r.booking_answers,
        booking_average: r.booking_average,
    })
    .collect();

    Ok(FeedbackStats {
        survey_enabled: settings.as_ref().is_some_and(|s| s.survey_enabled),
        booking_feedback_enabled: settings
            .as_ref()
            .is_some_and(|s| s.reservation_feedback_enabled),
        bug_reports: BugReportStats {
            received: bugs.received,
            from_guests: bugs.from_guests,
            wants_reply: bugs.wants_reply,
            handled: bugs.handled,
            median_handling_hours: bugs.median_handling_hours,
            open_now: bugs.open_now,
        },
        survey: SurveyStats {
            answered: survey.answered,
            dismissed: survey.dismissed,
            average_rating: survey.average_rating,
            distribution: survey.distribution,
            with_text: survey.with_text,
            unread_now: survey.unread_now,
        },
        bookings: BookingFeedbackStats {
            requested: bookings.requested,
            answered: bookings.answered,
            dismissed: bookings.dismissed,
            average_rating: bookings.average_rating,
            distribution: bookings.distribution,
            with_issues: bookings.with_issues,
            with_damage: bookings.with_damage,
            attendees_total: bookings.attendees_total,
            average_attendees: bookings.average_attendees,
            unhandled_now: bookings.unhandled_now,
            resources,
        },
        trend,
    })
}
