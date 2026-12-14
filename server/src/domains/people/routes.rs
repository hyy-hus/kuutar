use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::{Duration, Utc};
use uuid::Uuid;

use super::{
    db,
    models::{FINDABLE_DAYS, MAX_RESULTS, MIN_QUERY_CHARS, PeopleQuery, Person},
};
use crate::{
    domains::{
        auth::{
            AuthState,
            extractor::AuthUser,
            rate_limit::{self, Limit},
        },
        feedback::models::search_pattern,
        moderation::Viewer,
        reservations::{
            db as reservations_db,
            models::{ReservationStatus, ReservationWithOccurrences},
            routes::sanitize_reservation_for_role,
        },
        users::db as users_db,
    },
    errors::AppError,
};

/// Searches per user; generous for typing, tight enough to stop walking the member list
const SEARCH_LIMIT: Limit = Limit {
    action: "people_search",
    max: 60,
    window_secs: 60,
};
/// How far ahead a person's bookings are listed
const UPCOMING_DAYS: i64 = 365;

#[utoipa::path(
    get,
    path = "/people",
    tag = "People",
    security(("bearer_auth" = [])),
    params(PeopleQuery),
    responses(
        (status = 200, description = "People with bookings the caller can see, by name", body = [Person]),
        (status = 400, description = "The search is shorter than two characters"),
        (status = 401, description = "Not signed in"),
        (status = 429, description = "Too many searches; see Retry-After"),
    )
)]
#[tracing::instrument(skip(state, user))]
pub async fn search_people(
    State(state): State<AuthState>,
    user: AuthUser,
    Query(query): Query<PeopleQuery>,
) -> Result<Json<Vec<Person>>, AppError> {
    let q = query.q.trim();
    if q.chars().count() < MIN_QUERY_CHARS {
        return Err(AppError::BadRequest(format!(
            "Search with at least {MIN_QUERY_CHARS} characters."
        )));
    }
    let key = user.id.to_string();
    rate_limit::check(&state.pool, SEARCH_LIMIT, Some(&key)).await?;
    rate_limit::record(&state.pool, SEARCH_LIMIT, Some(&key)).await?;

    let viewer = Viewer::load(&state.pool, Some(&user)).await?;
    let group_ids = users_db::group_ids(&state.pool, user.id).await?;
    let pattern = search_pattern(Some(q)).unwrap_or_default();
    let since = Utc::now() - Duration::days(FINDABLE_DAYS);
    let people = db::search(
        &state.pool,
        &pattern,
        viewer.is_admin,
        &group_ids,
        since,
        MAX_RESULTS,
    )
    .await?;
    Ok(Json(people))
}

#[utoipa::path(
    get,
    path = "/people/{id}",
    tag = "People",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "The person's user id")),
    responses(
        (status = 200, description = "The person's name", body = Person),
        (status = 401, description = "Not signed in"),
        (status = 404, description = "No such person, or none the caller can look up"),
    )
)]
#[tracing::instrument(skip(state, user))]
pub async fn get_person(
    State(state): State<AuthState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Person>, AppError> {
    Ok(Json(findable(&state, &user, id).await?))
}

#[utoipa::path(
    get,
    path = "/people/{id}/reservations",
    tag = "People",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "The person's user id")),
    responses(
        (status = 200, description = "The person's upcoming reservations the caller can see in the calendar, soonest first", body = [ReservationWithOccurrences]),
        (status = 401, description = "Not signed in"),
        (status = 404, description = "No such person, or none the caller can look up"),
    )
)]
#[tracing::instrument(skip(state, user))]
pub async fn list_person_reservations(
    State(state): State<AuthState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<ReservationWithOccurrences>>, AppError> {
    findable(&state, &user, id).await?;
    let viewer = Viewer::load(&state.pool, Some(&user)).await?;
    let group_ids = users_db::group_ids(&state.pool, user.id).await?;
    let now = Utc::now();
    let mut reservations = reservations_db::list_filtered(
        &state.pool,
        now,
        now + Duration::days(UPCOMING_DAYS),
        None,
        // As in the calendar: staff see every status, everyone else confirmed ones
        (!viewer.is_admin).then_some(ReservationStatus::Confirmed),
        None,
        viewer.is_admin,
        None,
        &group_ids,
        None,
        Some(id),
    )
    .await?;
    reservations.sort_by_key(|r| r.occurrences.iter().map(|o| o.start_time).min());
    if !viewer.is_admin {
        reservations = reservations
            .into_iter()
            .map(|r| sanitize_reservation_for_role(r, &viewer))
            .collect();
    }
    Ok(Json(reservations))
}

async fn findable(state: &AuthState, user: &AuthUser, id: Uuid) -> Result<Person, AppError> {
    let viewer = Viewer::load(&state.pool, Some(user)).await?;
    let group_ids = users_db::group_ids(&state.pool, user.id).await?;
    let since = Utc::now() - Duration::days(FINDABLE_DAYS);
    db::find(&state.pool, id, viewer.is_admin, &group_ids, since)
        .await?
        .ok_or(AppError::NotFound)
}
