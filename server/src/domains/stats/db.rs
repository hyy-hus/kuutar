//! Database layer for the `stats` domain.
//!
//! Every figure covers a period (`from` inclusive, `to` exclusive) and optionally a set of
//! resources. Usage counts confirmed, non-deleted occurrences that overlap the period, clipped
//! to it, so a booking crossing the period edge only counts its hours inside. Calendar
//! bucketing happens in Europe/Helsinki so days, weeks and hours match what users see.
//!
//! The usage queries share the same `occ` CTE (clipped occurrences); keep its filters in step.

use sqlx::PgPool;
use uuid::Uuid;

use super::models::{
    AdminStats, ApprovalStats, ApprovalTrendPoint, CancellationStats, GroupStat, HeatCell,
    LeadTimeStats, MyStats, Period, ResourceUsage, TrendPoint, UsageStats, UsageTotals, UserStat,
};
use crate::errors::AppError;

/// Which occurrences a usage query covers
#[derive(Clone, Copy)]
struct Scope<'a> {
    period: &'a Period,
    /// Only occurrences on public resources
    public_only: bool,
    /// Only reservations owned by this user
    user_id: Option<Uuid>,
}

impl Scope<'_> {
    fn resource_ids(&self) -> Option<&[Uuid]> {
        self.period.resource_ids.as_deref()
    }

    fn period_hours(&self) -> f64 {
        (self.period.to - self.period.from).num_seconds() as f64 / 3600.0
    }
}

/// `part / whole`, or 0 when there is nothing to divide by
fn ratio(part: f64, whole: f64) -> f64 {
    if whole > 0.0 { part / whole } else { 0.0 }
}

async fn usage_totals(pool: &PgPool, scope: Scope<'_>) -> Result<UsageTotals, AppError> {
    let row = sqlx::query!(
        r#"
        WITH occ AS (
            SELECT occ.resource_id, r.user_id,
                   GREATEST(occ.start_time, $1) AS s,
                   LEAST(occ.end_time, $2) AS e
            FROM occurrences occ
            JOIN reservations r ON r.id = occ.reservation_id
            JOIN resources res ON res.id = occ.resource_id
            WHERE r.deleted_at IS NULL AND r.status = 'confirmed' AND res.deleted_at IS NULL
              AND occ.start_time < $2 AND occ.end_time > $1
              AND ($3::uuid[] IS NULL OR occ.resource_id = ANY($3))
              AND (NOT $4 OR res.is_public)
              AND ($5::uuid IS NULL OR r.user_id = $5)
        )
        SELECT
            COUNT(*) AS "occurrences!",
            COALESCE(SUM(EXTRACT(EPOCH FROM e - s)) / 3600, 0)::float8 AS "hours!",
            COUNT(DISTINCT resource_id) AS "resources_used!",
            COUNT(DISTINCT user_id) AS "bookers!",
            (SELECT COUNT(*) FROM resources res
              WHERE res.deleted_at IS NULL
                AND ($3::uuid[] IS NULL OR res.id = ANY($3))
                AND (NOT $4 OR res.is_public)) AS "resources_in_scope!"
        FROM occ
        "#,
        scope.period.from,
        scope.period.to,
        scope.resource_ids() as Option<&[Uuid]>,
        scope.public_only,
        scope.user_id
    )
    .fetch_one(pool)
    .await?;

    let occupancy = scope.user_id.is_none().then(|| {
        ratio(
            row.hours,
            row.resources_in_scope as f64 * scope.period_hours(),
        )
    });

    Ok(UsageTotals {
        occurrences: row.occurrences,
        hours: row.hours,
        resources_used: row.resources_used,
        resources_in_scope: row.resources_in_scope,
        occupancy,
        bookers: row.bookers,
    })
}

/// One row per bucket of the period, empty buckets included
async fn trend(pool: &PgPool, scope: Scope<'_>) -> Result<Vec<TrendPoint>, AppError> {
    let rows = sqlx::query!(
        r#"
        WITH occ AS (
            SELECT GREATEST(occ.start_time, $1) AS s,
                   LEAST(occ.end_time, $2) AS e
            FROM occurrences occ
            JOIN reservations r ON r.id = occ.reservation_id
            JOIN resources res ON res.id = occ.resource_id
            WHERE r.deleted_at IS NULL AND r.status = 'confirmed' AND res.deleted_at IS NULL
              AND occ.start_time < $2 AND occ.end_time > $1
              AND ($3::uuid[] IS NULL OR occ.resource_id = ANY($3))
              AND (NOT $4 OR res.is_public)
              AND ($5::uuid IS NULL OR r.user_id = $5)
        ),
        buckets AS (
            SELECT generate_series(
                date_trunc($6, $1 AT TIME ZONE 'Europe/Helsinki'),
                ($2 - interval '1 microsecond') AT TIME ZONE 'Europe/Helsinki',
                ('1 ' || $6)::interval
            ) AS b
        ),
        usage AS (
            SELECT date_trunc($6, s AT TIME ZONE 'Europe/Helsinki') AS b,
                   COUNT(*) AS c,
                   SUM(EXTRACT(EPOCH FROM e - s)) / 3600 AS h
            FROM occ
            GROUP BY 1
        )
        SELECT
            to_char(buckets.b, 'YYYY-MM-DD') AS "start!",
            COALESCE(usage.c, 0) AS "count!",
            COALESCE(usage.h, 0)::float8 AS "hours!"
        FROM buckets
        LEFT JOIN usage ON usage.b = buckets.b
        ORDER BY buckets.b
        "#,
        scope.period.from,
        scope.period.to,
        scope.resource_ids() as Option<&[Uuid]>,
        scope.public_only,
        scope.user_id,
        scope.period.bucket.unit()
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| TrendPoint {
            start: r.start,
            count: r.count,
            hours: r.hours,
        })
        .collect())
}

/// Weekday × hour grid of booked time. A booking adds the part of it that falls in each hour
/// it covers, so a 17–20 booking fills 17, 18 and 19.
async fn busy_hours(
    pool: &PgPool,
    scope: Scope<'_>,
    resources_in_scope: i64,
) -> Result<Vec<HeatCell>, AppError> {
    // Finnish UTC offsets are whole hours, so UTC hour boundaries are local hour boundaries
    let rows = sqlx::query!(
        r#"
        WITH occ AS (
            SELECT GREATEST(occ.start_time, $1) AS s,
                   LEAST(occ.end_time, $2) AS e
            FROM occurrences occ
            JOIN reservations r ON r.id = occ.reservation_id
            JOIN resources res ON res.id = occ.resource_id
            WHERE r.deleted_at IS NULL AND r.status = 'confirmed' AND res.deleted_at IS NULL
              AND occ.start_time < $2 AND occ.end_time > $1
              AND ($3::uuid[] IS NULL OR occ.resource_id = ANY($3))
              AND (NOT $4 OR res.is_public)
              AND ($5::uuid IS NULL OR r.user_id = $5)
        ),
        slots AS (
            SELECT
                EXTRACT(ISODOW FROM h AT TIME ZONE 'Europe/Helsinki')::int4 - 1 AS wd,
                EXTRACT(HOUR FROM h AT TIME ZONE 'Europe/Helsinki')::int4 AS hr,
                COUNT(*) AS n
            FROM generate_series(date_trunc('hour', $1), $2 - interval '1 microsecond', interval '1 hour') AS h
            GROUP BY 1, 2
        ),
        booked AS (
            SELECT
                EXTRACT(ISODOW FROM h AT TIME ZONE 'Europe/Helsinki')::int4 - 1 AS wd,
                EXTRACT(HOUR FROM h AT TIME ZONE 'Europe/Helsinki')::int4 AS hr,
                SUM(EXTRACT(EPOCH FROM LEAST(occ.e, h + interval '1 hour') - GREATEST(occ.s, h))) / 3600 AS hours
            FROM occ,
                 generate_series(date_trunc('hour', occ.s), occ.e - interval '1 microsecond', interval '1 hour') AS h
            GROUP BY 1, 2
        ),
        grid AS (
            SELECT wd, hr FROM generate_series(0, 6) AS wd, generate_series(0, 23) AS hr
        )
        SELECT
            grid.wd AS "weekday!",
            grid.hr AS "hour!",
            COALESCE(booked.hours, 0)::float8 AS "hours!",
            COALESCE(slots.n, 0) AS "slots!"
        FROM grid
        LEFT JOIN slots ON slots.wd = grid.wd AND slots.hr = grid.hr
        LEFT JOIN booked ON booked.wd = grid.wd AND booked.hr = grid.hr
        ORDER BY 1, 2
        "#,
        scope.period.from,
        scope.period.to,
        scope.resource_ids() as Option<&[Uuid]>,
        scope.public_only,
        scope.user_id
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| HeatCell {
            weekday: r.weekday,
            hour: r.hour,
            hours: r.hours,
            occupancy: ratio(r.hours, (r.slots * resources_in_scope) as f64),
        })
        .collect())
}

/// Resources in scope, busiest first. For a user only the resources they booked; otherwise
/// every resource, unused ones included.
async fn resource_usage(
    pool: &PgPool,
    scope: Scope<'_>,
    limit: Option<i64>,
) -> Result<Vec<ResourceUsage>, AppError> {
    let rows = sqlx::query!(
        r#"
        WITH occ AS (
            SELECT occ.resource_id,
                   GREATEST(occ.start_time, $1) AS s,
                   LEAST(occ.end_time, $2) AS e
            FROM occurrences occ
            JOIN reservations r ON r.id = occ.reservation_id
            JOIN resources res ON res.id = occ.resource_id
            WHERE r.deleted_at IS NULL AND r.status = 'confirmed' AND res.deleted_at IS NULL
              AND occ.start_time < $2 AND occ.end_time > $1
              AND ($3::uuid[] IS NULL OR occ.resource_id = ANY($3))
              AND (NOT $4 OR res.is_public)
              AND ($5::uuid IS NULL OR r.user_id = $5)
        ),
        usage AS (
            SELECT resource_id, COUNT(*) AS c, SUM(EXTRACT(EPOCH FROM e - s)) / 3600 AS h
            FROM occ
            GROUP BY resource_id
        )
        SELECT
            res.id AS "resource_id!",
            res.name AS "resource_name!",
            res.color,
            COALESCE(usage.c, 0) AS "count!",
            COALESCE(usage.h, 0)::float8 AS "hours!"
        FROM resources res
        LEFT JOIN usage ON usage.resource_id = res.id
        WHERE res.deleted_at IS NULL
          AND ($3::uuid[] IS NULL OR res.id = ANY($3))
          AND (NOT $4 OR res.is_public)
          AND ($5::uuid IS NULL OR usage.c IS NOT NULL)
        ORDER BY 5 DESC, 4 DESC, res.name
        LIMIT $6
        "#,
        scope.period.from,
        scope.period.to,
        scope.resource_ids() as Option<&[Uuid]>,
        scope.public_only,
        scope.user_id,
        limit
    )
    .fetch_all(pool)
    .await?;

    let period_hours = scope.period_hours();
    Ok(rows
        .into_iter()
        .map(|r| ResourceUsage {
            resource_id: r.resource_id,
            resource_name: r.resource_name,
            color: r.color,
            count: r.count,
            hours: r.hours,
            occupancy: ratio(r.hours, period_hours),
        })
        .collect())
}

async fn usage_stats(pool: &PgPool, scope: Scope<'_>) -> Result<UsageStats, AppError> {
    let totals = usage_totals(pool, scope).await?;
    let trend = trend(pool, scope).await?;
    let busy_hours = busy_hours(pool, scope, totals.resources_in_scope).await?;
    let resources = resource_usage(pool, scope, None).await?;
    Ok(UsageStats {
        totals,
        trend,
        busy_hours,
        resources,
    })
}

/// Usage of public resources; safe to show to anyone
pub async fn public_stats(pool: &PgPool, period: &Period) -> Result<UsageStats, AppError> {
    usage_stats(
        pool,
        Scope {
            period,
            public_only: true,
            user_id: None,
        },
    )
    .await
}

/// The given user's own reservations, including on private resources
pub async fn my_stats(pool: &PgPool, period: &Period, user_id: Uuid) -> Result<MyStats, AppError> {
    let scope = Scope {
        period,
        public_only: false,
        user_id: Some(user_id),
    };

    let counts = sqlx::query!(
        r#"
        SELECT
            (SELECT COUNT(*) FROM reservations
              WHERE user_id = $1 AND deleted_at IS NULL AND status = 'pending') AS "pending_now!",
            (SELECT COUNT(*) FROM reservations r
              WHERE r.user_id = $1 AND r.deleted_at IS NULL AND r.status = 'cancelled'
                AND EXISTS (
                    SELECT 1 FROM occurrences occ
                    WHERE occ.reservation_id = r.id
                      AND occ.start_time < $3 AND occ.end_time > $2
                      AND ($4::uuid[] IS NULL OR occ.resource_id = ANY($4))
                )) AS "cancelled!"
        "#,
        user_id,
        period.from,
        period.to,
        period.resource_ids.as_deref() as Option<&[Uuid]>
    )
    .fetch_one(pool)
    .await?;

    Ok(MyStats {
        totals: usage_totals(pool, scope).await?,
        trend: trend(pool, scope).await?,
        favourite_resources: resource_usage(pool, scope, Some(5)).await?,
        pending_now: counts.pending_now,
        cancelled: counts.cancelled,
    })
}

/// Decisions on requests in the period, from the status history. Round applications are
/// decided by the allocation and left out.
async fn approval_stats(pool: &PgPool, period: &Period) -> Result<ApprovalStats, AppError> {
    let ids = period.resource_ids.as_deref();

    let row = sqlx::query!(
        r#"
        WITH decisions AS (
            SELECT
                ev.to_status,
                r.user_id,
                r.cancelled_by,
                EXTRACT(EPOCH FROM ev.changed_at - (
                    SELECT MAX(p.changed_at) FROM reservation_status_events p
                    WHERE p.reservation_id = ev.reservation_id
                      AND p.to_status = 'pending' AND p.changed_at <= ev.changed_at
                )) / 3600 AS wait_hours
            FROM reservation_status_events ev
            JOIN reservations r ON r.id = ev.reservation_id
            WHERE ev.from_status = 'pending' AND ev.to_status IN ('confirmed', 'cancelled')
              AND ev.changed_at >= $1 AND ev.changed_at < $2
              AND r.deleted_at IS NULL AND r.round_id IS NULL
              AND ($3::uuid[] IS NULL OR EXISTS (
                  SELECT 1 FROM occurrences occ
                  WHERE occ.reservation_id = r.id AND occ.resource_id = ANY($3)))
        )
        SELECT
            COUNT(*) FILTER (WHERE to_status = 'confirmed') AS "approved!",
            COUNT(*) FILTER (WHERE to_status = 'cancelled' AND cancelled_by IS DISTINCT FROM user_id) AS "rejected!",
            COUNT(*) FILTER (WHERE to_status = 'cancelled' AND cancelled_by = user_id) AS "withdrawn!",
            (percentile_cont(0.5) WITHIN GROUP (ORDER BY wait_hours)
                FILTER (WHERE to_status = 'confirmed'))::float8 AS median_hours,
            (percentile_cont(0.9) WITHIN GROUP (ORDER BY wait_hours)
                FILTER (WHERE to_status = 'confirmed'))::float8 AS p90_hours,
            (SELECT COUNT(*) FROM reservation_status_events ev
              JOIN reservations r ON r.id = ev.reservation_id
              WHERE ev.from_status IS NULL AND ev.to_status = 'confirmed'
                AND ev.changed_at >= $1 AND ev.changed_at < $2
                AND r.deleted_at IS NULL AND r.round_id IS NULL AND r.source = 'kuutar'
                AND ($3::uuid[] IS NULL OR EXISTS (
                    SELECT 1 FROM occurrences occ
                    WHERE occ.reservation_id = r.id AND occ.resource_id = ANY($3)))
            ) AS "confirmed_on_creation!",
            -- Backfilled "waiting since creation" rows don't show that history was kept then
            (SELECT MIN(changed_at) FROM reservation_status_events
              WHERE from_status IS NOT NULL OR to_status <> 'pending') AS history_since
        FROM decisions
        "#,
        period.from,
        period.to,
        ids as Option<&[Uuid]>
    )
    .fetch_one(pool)
    .await?;

    let trend = sqlx::query!(
        r#"
        WITH decisions AS (
            SELECT
                date_trunc($4, ev.changed_at AT TIME ZONE 'Europe/Helsinki') AS b,
                EXTRACT(EPOCH FROM ev.changed_at - (
                    SELECT MAX(p.changed_at) FROM reservation_status_events p
                    WHERE p.reservation_id = ev.reservation_id
                      AND p.to_status = 'pending' AND p.changed_at <= ev.changed_at
                )) / 3600 AS wait_hours
            FROM reservation_status_events ev
            JOIN reservations r ON r.id = ev.reservation_id
            WHERE ev.from_status = 'pending' AND ev.to_status = 'confirmed'
              AND ev.changed_at >= $1 AND ev.changed_at < $2
              AND r.deleted_at IS NULL AND r.round_id IS NULL
              AND ($3::uuid[] IS NULL OR EXISTS (
                  SELECT 1 FROM occurrences occ
                  WHERE occ.reservation_id = r.id AND occ.resource_id = ANY($3)))
        ),
        buckets AS (
            SELECT generate_series(
                date_trunc($4, $1 AT TIME ZONE 'Europe/Helsinki'),
                ($2 - interval '1 microsecond') AT TIME ZONE 'Europe/Helsinki',
                ('1 ' || $4)::interval
            ) AS b
        ),
        per_bucket AS (
            SELECT b, COUNT(*) AS c,
                   percentile_cont(0.5) WITHIN GROUP (ORDER BY wait_hours) AS median
            FROM decisions
            GROUP BY b
        )
        SELECT
            to_char(buckets.b, 'YYYY-MM-DD') AS "start!",
            COALESCE(per_bucket.c, 0) AS "approved!",
            per_bucket.median::float8 AS median_hours
        FROM buckets
        LEFT JOIN per_bucket ON per_bucket.b = buckets.b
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
    .map(|r| ApprovalTrendPoint {
        start: r.start,
        approved: r.approved,
        median_hours: r.median_hours,
    })
    .collect();

    Ok(ApprovalStats {
        approved: row.approved,
        rejected: row.rejected,
        withdrawn: row.withdrawn,
        confirmed_on_creation: row.confirmed_on_creation,
        median_hours: row.median_hours,
        p90_hours: row.p90_hours,
        trend,
        history_since: row.history_since,
    })
}

/// System-wide figures including private resources
pub async fn admin_stats(pool: &PgPool, period: &Period) -> Result<AdminStats, AppError> {
    let scope = Scope {
        period,
        public_only: false,
        user_id: None,
    };
    let ids = period.resource_ids.as_deref();

    // Requests waiting now: round applications wait for the allocation, not for a decision
    let pending = sqlx::query!(
        r#"
        SELECT
            COUNT(*) AS "count!",
            (EXTRACT(EPOCH FROM now() - MIN(COALESCE(
                (SELECT MAX(ev.changed_at) FROM reservation_status_events ev
                  WHERE ev.reservation_id = r.id AND ev.to_status = 'pending'),
                r.created_at
            ))) / 3600)::float8 AS oldest_hours
        FROM reservations r
        WHERE r.deleted_at IS NULL AND r.status = 'pending' AND r.round_id IS NULL
          AND ($1::uuid[] IS NULL OR EXISTS (
              SELECT 1 FROM occurrences occ
              WHERE occ.reservation_id = r.id AND occ.resource_id = ANY($1)))
        "#,
        ids as Option<&[Uuid]>
    )
    .fetch_one(pool)
    .await?;

    // Reservations with an occurrence in the period. Round applications are left out: the
    // allocation cancels the ones it doesn't grant.
    let cancellations = sqlx::query!(
        r#"
        WITH rs AS (
            SELECT
                r.status,
                EXISTS (
                    SELECT 1 FROM occurrences o2
                    WHERE o2.reservation_id = r.id
                      AND o2.start_time > r.cancelled_at
                      AND o2.start_time < r.cancelled_at + interval '24 hours'
                ) AS late
            FROM reservations r
            WHERE r.deleted_at IS NULL AND r.round_id IS NULL
              AND EXISTS (
                  SELECT 1 FROM occurrences occ
                  JOIN resources res ON res.id = occ.resource_id
                  WHERE occ.reservation_id = r.id AND res.deleted_at IS NULL
                    AND occ.start_time < $2 AND occ.end_time > $1
                    AND ($3::uuid[] IS NULL OR occ.resource_id = ANY($3))
              )
        )
        SELECT
            COUNT(*) AS "reservations!",
            COUNT(*) FILTER (WHERE status = 'cancelled') AS "cancelled!",
            COUNT(*) FILTER (WHERE status = 'cancelled' AND late) AS "late!"
        FROM rs
        "#,
        period.from,
        period.to,
        ids as Option<&[Uuid]>
    )
    .fetch_one(pool)
    .await?;

    // How far ahead confirmed reservations whose first occurrence is in the period were made
    let lead = sqlx::query!(
        r#"
        WITH firsts AS (
            SELECT r.created_at, MIN(occ.start_time) AS first_start
            FROM reservations r
            JOIN occurrences occ ON occ.reservation_id = r.id
            JOIN resources res ON res.id = occ.resource_id
            WHERE r.deleted_at IS NULL AND r.status = 'confirmed'
              AND r.round_id IS NULL AND r.source = 'kuutar'
              AND res.deleted_at IS NULL
              AND ($3::uuid[] IS NULL OR occ.resource_id = ANY($3))
            GROUP BY r.id, r.created_at
        )
        SELECT
            COUNT(*) FILTER (WHERE first_start - created_at < interval '1 day') AS "same_day!",
            COUNT(*) FILTER (WHERE first_start - created_at >= interval '1 day'
                               AND first_start - created_at < interval '7 days') AS "week!",
            COUNT(*) FILTER (WHERE first_start - created_at >= interval '7 days'
                               AND first_start - created_at < interval '28 days') AS "month!",
            COUNT(*) FILTER (WHERE first_start - created_at >= interval '28 days') AS "longer!"
        FROM firsts
        WHERE first_start >= $1 AND first_start < $2
        "#,
        period.from,
        period.to,
        ids as Option<&[Uuid]>
    )
    .fetch_one(pool)
    .await?;

    let groups = sqlx::query!(
        r#"
        WITH occ AS (
            SELECT r.user_id,
                   GREATEST(occ.start_time, $1) AS s,
                   LEAST(occ.end_time, $2) AS e
            FROM occurrences occ
            JOIN reservations r ON r.id = occ.reservation_id
            JOIN resources res ON res.id = occ.resource_id
            WHERE r.deleted_at IS NULL AND r.status = 'confirmed' AND res.deleted_at IS NULL
              AND occ.start_time < $2 AND occ.end_time > $1
              AND ($3::uuid[] IS NULL OR occ.resource_id = ANY($3))
        )
        SELECT
            g.id AS "group_id!",
            g.name AS "group_name!",
            COUNT(*) AS "count!",
            (SUM(EXTRACT(EPOCH FROM occ.e - occ.s)) / 3600)::float8 AS "hours!"
        FROM occ
        -- A booker in several groups counts for each of them
        JOIN user_groups ug ON ug.user_id = occ.user_id
        JOIN groups g ON g.id = ug.group_id AND g.deleted_at IS NULL
        GROUP BY g.id, g.name
        ORDER BY 4 DESC, g.name
        "#,
        period.from,
        period.to,
        ids as Option<&[Uuid]>
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| GroupStat {
        group_id: r.group_id,
        group_name: r.group_name,
        count: r.count,
        hours: r.hours,
    })
    .collect();

    let top_users = sqlx::query!(
        r#"
        WITH occ AS (
            SELECT r.user_id,
                   GREATEST(occ.start_time, $1) AS s,
                   LEAST(occ.end_time, $2) AS e
            FROM occurrences occ
            JOIN reservations r ON r.id = occ.reservation_id
            JOIN resources res ON res.id = occ.resource_id
            WHERE r.deleted_at IS NULL AND r.status = 'confirmed' AND res.deleted_at IS NULL
              AND occ.start_time < $2 AND occ.end_time > $1
              AND ($3::uuid[] IS NULL OR occ.resource_id = ANY($3))
        )
        SELECT
            u.id AS "user_id!",
            u.email AS "email!",
            COUNT(*) AS "count!",
            (SUM(EXTRACT(EPOCH FROM occ.e - occ.s)) / 3600)::float8 AS "hours!"
        FROM occ
        JOIN users u ON u.id = occ.user_id
        GROUP BY u.id, u.email
        ORDER BY 4 DESC, u.email
        LIMIT 5
        "#,
        period.from,
        period.to,
        ids as Option<&[Uuid]>
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| UserStat {
        user_id: r.user_id,
        email: r.email,
        count: r.count,
        hours: r.hours,
    })
    .collect();

    let new_users = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "count!" FROM users
        WHERE deleted_at IS NULL AND created_at >= $1 AND created_at < $2
        "#,
        period.from,
        period.to
    )
    .fetch_one(pool)
    .await?;

    Ok(AdminStats {
        usage: usage_stats(pool, scope).await?,
        pending_now: pending.count,
        oldest_pending_hours: pending.oldest_hours,
        approvals: approval_stats(pool, period).await?,
        cancellations: CancellationStats {
            reservations: cancellations.reservations,
            cancelled: cancellations.cancelled,
            late: cancellations.late,
        },
        lead_time: LeadTimeStats {
            same_day: lead.same_day,
            week: lead.week,
            month: lead.month,
            longer: lead.longer,
        },
        groups,
        top_users,
        new_users,
        feedback: super::feedback::feedback_stats(pool, period).await?,
    })
}
