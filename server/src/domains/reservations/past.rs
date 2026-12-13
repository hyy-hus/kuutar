//! The caller's own past bookings, newest first, with the state of their feedback. A booking
//! is a reservation's occurrences that share a start time (one per resource), the same unit
//! that post-reservation feedback is asked about.

use axum::{
    Json,
    extract::{Query, State},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, types::Json as SqlJson};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    domains::{
        auth::{AuthState, extractor::AuthUser},
        feedback::{
            models::{page_limit, page_offset},
            reservation::models::FeedbackResource,
        },
    },
    errors::AppError,
};

/// Where the feedback on a booking stands
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum BookingFeedbackState {
    /// Asked, not answered yet
    Open,
    Answered,
    /// Skipped on the home page; can still be answered
    Dismissed,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PastBookingFeedback {
    /// The feedback request
    pub id: Uuid,
    pub state: BookingFeedbackState,
    /// Only when answered
    pub rating: Option<i16>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PastBooking {
    pub reservation_id: Uuid,
    pub title: String,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    #[schema(value_type = Vec<FeedbackResource>)]
    pub resources: SqlJson<Vec<FeedbackResource>>,
    /// None when no feedback was asked (before the feature, or while it was off)
    pub feedback: Option<PastBookingFeedback>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PastBookingPage {
    pub items: Vec<PastBooking>,
    pub total: i64,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PastBookingsQuery {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// `user_id`'s bookings of confirmed reservations that have ended by `now`, newest first
pub async fn list(
    pool: &PgPool,
    user_id: Uuid,
    now: DateTime<Utc>,
    limit: i64,
    offset: i64,
) -> Result<PastBookingPage, AppError> {
    let rows = sqlx::query!(
        r#"
        SELECT o.reservation_id, r.title, o.start_time, max(o.end_time) AS "end_time!",
               json_agg(json_build_object('id', res.id, 'name', res.name) ORDER BY res.name)
                   AS "resources!: SqlJson<Vec<FeedbackResource>>",
               f.id AS "feedback_id?", f.answered_at, f.dismissed_at, f.rating
        FROM occurrences o
        JOIN reservations r ON r.id = o.reservation_id
        JOIN resources res ON res.id = o.resource_id
        LEFT JOIN reservation_feedback f
            ON f.reservation_id = o.reservation_id AND f.start_time = o.start_time
        WHERE r.user_id = $1 AND r.status = 'confirmed' AND r.deleted_at IS NULL
          AND o.start_time < $2
        GROUP BY o.reservation_id, r.id, o.start_time, f.id
        HAVING max(o.end_time) <= $2
        ORDER BY max(o.end_time) DESC, o.reservation_id
        LIMIT $3 OFFSET $4
        "#,
        user_id,
        now,
        limit,
        offset,
    )
    .fetch_all(pool)
    .await?;

    let total = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "count!" FROM (
            SELECT 1
            FROM occurrences o
            JOIN reservations r ON r.id = o.reservation_id
            WHERE r.user_id = $1 AND r.status = 'confirmed' AND r.deleted_at IS NULL
              AND o.start_time < $2
            GROUP BY o.reservation_id, o.start_time
            HAVING max(o.end_time) <= $2
        ) bookings
        "#,
        user_id,
        now,
    )
    .fetch_one(pool)
    .await?;

    let items = rows
        .into_iter()
        .map(|row| PastBooking {
            reservation_id: row.reservation_id,
            title: row.title,
            start_time: row.start_time,
            end_time: row.end_time,
            resources: row.resources,
            feedback: row.feedback_id.map(|id| PastBookingFeedback {
                id,
                state: if row.answered_at.is_some() {
                    BookingFeedbackState::Answered
                } else if row.dismissed_at.is_some() {
                    BookingFeedbackState::Dismissed
                } else {
                    BookingFeedbackState::Open
                },
                rating: row.rating,
            }),
        })
        .collect();
    Ok(PastBookingPage { items, total })
}

/// GET /reservations/me/past
#[utoipa::path(
    get,
    path = "/reservations/me/past",
    tag = "Reservations",
    security(("bearer_auth" = [])),
    params(PastBookingsQuery),
    responses(
        (status = 200, description = "The requester's ended bookings, newest first, with their feedback", body = PastBookingPage),
        (status = 401, description = "Unauthorized"),
    )
)]
#[tracing::instrument(skip(state, user))]
pub async fn list_my_past_bookings(
    State(state): State<AuthState>,
    user: AuthUser,
    Query(query): Query<PastBookingsQuery>,
) -> Result<Json<PastBookingPage>, AppError> {
    Ok(Json(
        list(
            &state.pool,
            user.id,
            Utc::now(),
            page_limit(query.limit),
            page_offset(query.offset),
        )
        .await?,
    ))
}
