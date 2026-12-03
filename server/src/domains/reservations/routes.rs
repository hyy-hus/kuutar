use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;
use validator::Validate;

use super::{
    db,
    models::{
        CancelReservationPayload, CheckConflictsQuery, CreateOccurrencePayload,
        CreateReservationPayload, ListReservationsQuery, Occurrence, ReservationStatus,
        ReservationWithOccurrences, SplitReservationPayload, UpdateReservationPayload,
    },
};
use crate::{
    domains::{
        auth::{
            AuthState,
            extractor::{AuthUser, OptionalAuthUser, RequireAdmin},
        },
        email_templates::{models::EmailTemplateKey, notify},
        reservations::models::{BatchImportReport, PortableReservationImport},
        users::{db as users_db, models::Role},
    },
    errors::AppError,
};

const MAX_SEARCH_RANGE_DAYS: i64 = 365;
/// How far `upcoming=true` looks; in practice "no end"
const UPCOMING_HORIZON_DAYS: i64 = 100 * 365;

/// Helper function to check if non-admin users are creating recurring reservations
/// on resources that explicitly allow recurrence.
async fn validate_recurring_permission(
    pool: &PgPool,
    rrule: Option<&str>,
    occurrences: &[CreateOccurrencePayload],
    user_role: Role,
) -> Result<(), AppError> {
    // Admins bypass recurrence checks; non-recurring requests require no check
    if user_role == Role::Admin || rrule.is_none() {
        return Ok(());
    }

    // Extract all unique resource IDs across the occurrences
    let resource_ids: Vec<Uuid> = occurrences.iter().map(|occ| occ.resource_id).collect();

    if resource_ids.is_empty() {
        return Ok(());
    }

    // Query for any selected resources where allow_recurring is false
    let invalid_resources = sqlx::query!(
        r#"
        SELECT name 
        FROM resources 
        WHERE id = ANY($1) AND allow_recurring = FALSE AND deleted_at IS NULL
        "#,
        &resource_ids
    )
    .fetch_all(pool)
    .await?;

    if !invalid_resources.is_empty() {
        let names: Vec<String> = invalid_resources.into_iter().map(|r| r.name).collect();
        return Err(AppError::Forbidden(format!(
            "Toistuvat varaukset eivät ole sallittuja seuraaville resursseille: {}",
            names.join(", ")
        )));
    }

    Ok(())
}

/// Helper function to strip admin-only fields for non-admin callers.
/// Contact details stay visible to the reservation's owner.
fn sanitize_reservation_for_role(
    mut res: ReservationWithOccurrences,
    is_admin: bool,
    viewer_id: Option<Uuid>,
) -> ReservationWithOccurrences {
    if !is_admin {
        res.reservation.user_email = None;
        res.reservation.admin_notes = None;
        if viewer_id != Some(res.reservation.user_id) {
            res.reservation.message_to_admins = None;
            res.reservation.contact_person = None;
            res.reservation.contact_email = None;
            res.reservation.contact_phone = None;
        }
    }
    res
}

#[utoipa::path(
    get,
    path = "/reservations",
    tag = "Reservations",
    params(ListReservationsQuery),
    responses(
        (status = 200, description = "Public calendar reservations", body = [ReservationWithOccurrences]),
        (status = 400, description = "Invalid date window or range exceeds maximum limit"),
        (status = 403, description = "A non-admin asked for pending or cancelled reservations, or for `upcoming` or `ended`"),
        (status = 422, description = "Validation error")
    )
)]
#[tracing::instrument(skip(auth_state, opt_user))]
pub async fn list_reservations(
    State(auth_state): State<AuthState>,
    opt_user: OptionalAuthUser,
    Query(query): Query<ListReservationsQuery>,
) -> Result<Json<Vec<ReservationWithOccurrences>>, AppError> {
    query.validate()?;

    let is_admin = opt_user
        .0
        .as_ref()
        .map(|u| u.role == Role::Admin)
        .unwrap_or(false);
    let upcoming = query.upcoming.unwrap_or(false);
    let ended = query.ended.unwrap_or(false);

    if ended {
        if !is_admin {
            return Err(AppError::Forbidden(
                "Only admins can list ended requests.".to_string(),
            ));
        }
        if upcoming
            || query.status != Some(ReservationStatus::Pending)
            || query.start_date.is_some()
            || query.end_date.is_some()
        {
            return Err(AppError::BadRequest(
                "ended requires status=pending and no dates.".to_string(),
            ));
        }
        let now = chrono::Utc::now();
        let listed = db::list_filtered(
            &auth_state.pool,
            DateTime::<Utc>::UNIX_EPOCH,
            now,
            query.resource_id,
            Some(ReservationStatus::Pending),
            query.round_id,
            true,
            None,
            None,
        )
        .await?;
        // The listing only holds occurrences up to now; drop requests that also have later ones
        let ids: Vec<Uuid> = listed.iter().map(|r| r.reservation.id).collect();
        let still_ahead = db::ids_with_occurrences_after(&auth_state.pool, &ids, now).await?;
        return Ok(Json(
            listed
                .into_iter()
                .filter(|r| !still_ahead.contains(&r.reservation.id))
                .collect(),
        ));
    }

    if upcoming {
        if !is_admin {
            return Err(AppError::Forbidden(
                "Only admins can list upcoming requests.".to_string(),
            ));
        }
        // Open-ended only for the (small) pending queue, never for every status
        if query.status != Some(ReservationStatus::Pending) || query.end_date.is_some() {
            return Err(AppError::BadRequest(
                "upcoming requires status=pending and no end_date.".to_string(),
            ));
        }
    } else if !query.validate_range(MAX_SEARCH_RANGE_DAYS) {
        return Err(AppError::BadRequest(format!(
            "Invalid date range: max span is {MAX_SEARCH_RANGE_DAYS} days."
        )));
    }

    let start_date = query.start_date.unwrap_or_else(chrono::Utc::now);
    let end_date = match query.end_date {
        Some(end) => end,
        // Far enough for any request; Postgres and chrono both handle it
        None if upcoming => start_date + chrono::TimeDelta::days(UPCOMING_HORIZON_DAYS),
        None => start_date + chrono::TimeDelta::days(30),
    };
    let viewer_group_id = opt_user.0.as_ref().map(|u| u.group_id);

    // Pending and cancelled reservations are admin-only: they show who asked for what before
    // (or without) a decision. Users see their own through `/reservations/me`.
    if !is_admin
        && query
            .status
            .is_some_and(|s| s != ReservationStatus::Confirmed)
    {
        return Err(AppError::Forbidden(
            "Only admins can list pending or cancelled reservations.".to_string(),
        ));
    }

    // Admins see every status unless they ask for one; everyone else sees confirmed only
    let effective_status = query.status.or_else(|| {
        if is_admin {
            None
        } else {
            Some(ReservationStatus::Confirmed)
        }
    });

    let reservations = db::list_filtered(
        &auth_state.pool,
        start_date,
        end_date,
        query.resource_id,
        effective_status,
        query.round_id,
        is_admin,
        None,
        viewer_group_id,
    )
    .await?;

    Ok(Json(reservations))
}

#[utoipa::path(
    get,
    path = "/reservations/me",
    tag = "Reservations",
    security(("bearer_auth" = [])),
    params(ListReservationsQuery),
    responses(
        (status = 200, description = "Current user's own reservations", body = [ReservationWithOccurrences]),
        (status = 401, description = "Unauthorized")
    )
)]
#[tracing::instrument(skip(auth_state, auth_user))]
pub async fn list_my_reservations(
    State(auth_state): State<AuthState>,
    auth_user: AuthUser,
    Query(query): Query<ListReservationsQuery>,
) -> Result<Json<Vec<ReservationWithOccurrences>>, AppError> {
    query.validate()?;

    if !query.validate_range(MAX_SEARCH_RANGE_DAYS) {
        return Err(AppError::BadRequest(format!(
            "Invalid date range: max span is {MAX_SEARCH_RANGE_DAYS} days."
        )));
    }

    let start_date = query.start_date.unwrap_or_else(chrono::Utc::now);
    let end_date = query
        .end_date
        .unwrap_or_else(|| start_date + chrono::TimeDelta::days(30));
    let is_admin = auth_user.role == Role::Admin;

    let reservations = db::list_filtered(
        &auth_state.pool,
        start_date,
        end_date,
        query.resource_id,
        query.status,
        query.round_id,
        is_admin,
        Some(auth_user.id),
        Some(auth_user.group_id),
    )
    .await?;

    Ok(Json(reservations))
}

#[utoipa::path(
    get,
    path = "/reservations/{id}",
    tag = "Reservations",
    params(
        ("id" = Uuid, Path, description = "Reservation UUID")
    ),
    responses(
        (status = 200, description = "Reservation details", body = ReservationWithOccurrences),
        (status = 404, description = "Reservation not found")
    )
)]
#[tracing::instrument(skip(auth_state, opt_user))]
pub async fn get_reservation(
    State(auth_state): State<AuthState>,
    Path(id): Path<Uuid>,
    opt_user: OptionalAuthUser,
) -> Result<Json<ReservationWithOccurrences>, AppError> {
    let is_admin = opt_user
        .0
        .as_ref()
        .map(|u| u.role == Role::Admin)
        .unwrap_or(false);
    let viewer_id = opt_user.0.as_ref().map(|u| u.id);

    let reservation = db::find_by_id(&auth_state.pool, id, true).await?;
    Ok(Json(sanitize_reservation_for_role(
        reservation,
        is_admin,
        viewer_id,
    )))
}

#[utoipa::path(
    post,
    path = "/reservations",
    tag = "Reservations",
    security(("bearer_auth" = [])),
    request_body = CreateReservationPayload,
    responses(
        (status = 201, description = "Reservation created successfully", body = ReservationWithOccurrences),
        (status = 400, description = "Invalid occurrence interval times or exceeds reservable_until date"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Forbidden - Recurrence disallowed for one or more resources"),
        (status = 422, description = "Validation error")
    )
)]
#[tracing::instrument(skip(auth_state, auth_user))]
pub async fn create_reservation(
    State(auth_state): State<AuthState>,
    auth_user: AuthUser,
    Json(mut payload): Json<CreateReservationPayload>,
) -> Result<(StatusCode, Json<ReservationWithOccurrences>), AppError> {
    payload.validate()?;

    let is_admin = auth_user.role == Role::Admin;

    // Admins can reserve on behalf of another user; everyone else only for themselves
    let owner_id = match payload.user_id {
        Some(user_id) if user_id != auth_user.id => {
            if !is_admin {
                return Err(AppError::Forbidden(
                    "Vain ylläpitäjä voi tehdä varauksen toisen käyttäjän puolesta.".to_string(),
                ));
            }
            users_db::get_user(&auth_state.pool, user_id).await?.id
        }
        _ => auth_user.id,
    };

    // 1. Validate recurring permissions for non-admins
    validate_recurring_permission(
        &auth_state.pool,
        payload.rrule.as_deref(),
        &payload.occurrences,
        auth_user.role,
    )
    .await?;

    // 2. Validate occurrences against the resources' durations, reservable_until boundary and
    // booking window. Round applications are for a future period by design, so the window
    // does not apply to them.
    db::validate_resource_limits(
        &auth_state.pool,
        is_admin,
        payload.round_id.is_none(),
        &payload.occurrences,
    )
    .await?;

    // 3. Validate that the owner's group may see and reserve the chosen resources
    db::validate_resource_visibility(
        &auth_state.pool,
        owner_id,
        is_admin,
        &[],
        &payload.occurrences,
    )
    .await?;
    db::validate_resource_group_access(
        &auth_state.pool,
        owner_id,
        is_admin,
        &[],
        &payload.occurrences,
    )
    .await?;

    // 4. Validate occurrences against time restrictions
    db::validate_occurrence_restrictions(
        &auth_state.pool,
        owner_id,
        is_admin,
        &payload.occurrences,
    )
    .await?;

    // 5. Non-admin users get Pending unless every resource auto-confirms for them;
    // clear admin-only fields if supplied
    if payload.round_id.is_some() {
        // Round applications wait for the allocation, whoever creates them
        payload.status = Some(ReservationStatus::Pending);
        if !is_admin {
            payload.admin_notes = None;
        }
    } else if !is_admin {
        let resource_ids: Vec<Uuid> = payload.occurrences.iter().map(|o| o.resource_id).collect();
        payload.status = Some(
            if db::should_auto_confirm(&auth_state.pool, owner_id, &resource_ids).await? {
                ReservationStatus::Confirmed
            } else {
                ReservationStatus::Pending
            },
        );
        payload.admin_notes = None;
    }

    if !payload.validate_occurrence_times() {
        return Err(AppError::BadRequest(
            "Occurrence start_time must be before end_time".to_string(),
        ));
    }

    let reservation = db::create(&auth_state.pool, owner_id, payload, !is_admin).await?;

    // Pending reservations get an acknowledgement; ones an admin creates as
    // confirmed get the confirmation straight away.
    let template = match reservation.reservation.status {
        ReservationStatus::Pending => Some(EmailTemplateKey::ReservationCreated),
        ReservationStatus::Confirmed => Some(EmailTemplateKey::ReservationConfirmed),
        ReservationStatus::Cancelled => None,
    };
    if let Some(key) = template {
        notify::spawn_reservation_email(
            &auth_state.pool,
            &auth_state.config,
            key,
            reservation.reservation.id,
        );
    }

    let sanitized = sanitize_reservation_for_role(reservation, is_admin, Some(auth_user.id));

    Ok((StatusCode::CREATED, Json(sanitized)))
}

#[utoipa::path(
    post,
    path = "/reservations/check-conflicts",
    tag = "Reservations",
    security(("bearer_auth" = [])),
    params(CheckConflictsQuery),
    request_body = [CreateOccurrencePayload],
    responses(
        (status = 200, description = "List of conflicting occurrences", body = [Occurrence]),
        (status = 401, description = "Unauthorized")
    )
)]
#[tracing::instrument(skip(auth_state, auth_user))]
pub async fn check_reservation_conflicts(
    State(auth_state): State<AuthState>,
    auth_user: AuthUser,
    Query(query): Query<CheckConflictsQuery>,
    Json(payload): Json<Vec<CreateOccurrencePayload>>,
) -> Result<Json<Vec<Occurrence>>, AppError> {
    // Admins also see overlaps with pending reservations; others only with confirmed ones
    let include_pending = auth_user.role == Role::Admin;
    let conflicts = db::check_conflicts(
        &auth_state.pool,
        &payload,
        query.exclude_reservation_id,
        include_pending,
    )
    .await?;
    Ok(Json(conflicts))
}

#[utoipa::path(
    patch,
    path = "/reservations/{id}",
    tag = "Reservations",
    security(("bearer_auth" = [])),
    params(
        ("id" = Uuid, Path, description = "Reservation UUID")
    ),
    request_body = UpdateReservationPayload,
    responses(
        (status = 200, description = "Reservation updated successfully", body = ReservationWithOccurrences),
        (status = 400, description = "Exceeds reservable_until date boundary"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Forbidden - Admin access required"),
        (status = 404, description = "Reservation not found"),
        (status = 422, description = "Validation error")
    )
)]
#[tracing::instrument(skip(auth_state, auth_user))]
pub async fn update_reservation(
    State(auth_state): State<AuthState>,
    Path(id): Path<Uuid>,
    auth_user: AuthUser,
    Json(mut payload): Json<UpdateReservationPayload>,
) -> Result<Json<ReservationWithOccurrences>, AppError> {
    payload.validate()?;

    let is_admin = auth_user.role == Role::Admin;
    let existing = db::find_by_id(&auth_state.pool, id, true).await?;

    if existing.reservation.source == "outlook" {
        // Outlook is the source of truth; only the internal notes are editable here
        let only_notes = payload.admin_notes.is_some()
            && payload.title.is_none()
            && payload.description.is_none()
            && payload.message_to_admins.is_none()
            && payload.occurrences.is_none()
            && payload.rrule.is_none()
            && payload.status.is_none()
            && payload.contact_person.is_none()
            && payload.contact_email.is_none()
            && payload.contact_phone.is_none();
        if !is_admin || !only_notes {
            return Err(AppError::Conflict(
                "Tämä varaus tulee Outlookista. Muokkaa tai peru se Outlookissa.".to_string(),
            ));
        }
    }

    // Applications in an unfinished round are decided by the round's allocation, so nobody
    // approves or reopens one by hand (cancelling is still possible via /cancel)
    if let Some(round_id) = existing.reservation.round_id
        && payload
            .status
            .is_some_and(|s| s != existing.reservation.status)
        && payload.status != Some(ReservationStatus::Cancelled)
    {
        let round = crate::domains::rounds::db::find(&auth_state.pool, round_id).await?;
        if round.status == crate::domains::rounds::models::RoundStatus::Active {
            return Err(AppError::Conflict(
                "Varauskierroksen hakemukset ratkaistaan kierroksen jaossa. Päätä kierros hyväksyäksesi varaukset.".to_string(),
            ));
        }
    }

    if payload.status == Some(ReservationStatus::Cancelled)
        && existing.reservation.status != ReservationStatus::Cancelled
    {
        return Err(AppError::BadRequest(
            "Käytä varauksen perumiseen POST /reservations/{id}/cancel.".to_string(),
        ));
    }

    if !is_admin {
        if existing.reservation.user_id != auth_user.id {
            return Err(AppError::Forbidden(
                "Et voi muokata toisen käyttäjän varausta.".to_string(),
            ));
        }

        // Cancelling has its own endpoint, and only admins can reopen a cancelled reservation
        if existing.reservation.status == ReservationStatus::Cancelled {
            return Err(AppError::Forbidden(
                "Peruttua varausta voi muokata vain ylläpitäjä.".to_string(),
            ));
        }

        // Applications in an unfinished round stay pending; only the text can change, and only
        // while applications are open. Withdrawing is done by cancelling.
        let round_locked = match existing.reservation.round_id {
            Some(round_id) => {
                let round = crate::domains::rounds::db::find(&auth_state.pool, round_id).await?;
                round.status == crate::domains::rounds::models::RoundStatus::Active
            }
            None => false,
        };
        if round_locked {
            if payload.occurrences.is_some() || payload.rrule.is_some() {
                return Err(AppError::Forbidden(
                    "Kierroshakemuksen ajankohtaa ei voi muuttaa. Peru hakemus ja hae uudelleen."
                        .to_string(),
                ));
            }
            crate::domains::rounds::db::ensure_window_open(
                &auth_state.pool,
                existing.reservation.round_id.unwrap_or_default(),
            )
            .await?;
            payload.status = None;
        } else {
            // An edit needs re-approval unless every resource auto-confirms for the owner
            let resource_ids: Vec<Uuid> = match &payload.occurrences {
                Some(occurrences) => occurrences.iter().map(|o| o.resource_id).collect(),
                None => existing.occurrences.iter().map(|o| o.resource_id).collect(),
            };
            payload.status = Some(
                if db::should_auto_confirm(&auth_state.pool, auth_user.id, &resource_ids).await? {
                    ReservationStatus::Confirmed
                } else {
                    ReservationStatus::Pending
                },
            );
            payload.mark_printed = Some(false);
        }

        // Non-admins cannot update admin notes (contact fields are theirs to edit)
        payload.admin_notes = None;
    }

    // Validate new occurrences against reservable_until boundary and time restrictions
    if let Some(ref new_occurrences) = payload.occurrences {
        validate_recurring_permission(
            &auth_state.pool,
            payload.rrule.as_deref(),
            new_occurrences,
            auth_user.role,
        )
        .await?;
        db::validate_resource_limits(
            &auth_state.pool,
            is_admin,
            existing.reservation.round_id.is_none(),
            new_occurrences,
        )
        .await?;

        // Only resources newly added to the reservation need visibility and group access
        let existing_resource_ids: Vec<Uuid> =
            existing.occurrences.iter().map(|o| o.resource_id).collect();
        db::validate_resource_visibility(
            &auth_state.pool,
            auth_user.id,
            is_admin,
            &existing_resource_ids,
            new_occurrences,
        )
        .await?;
        db::validate_resource_group_access(
            &auth_state.pool,
            auth_user.id,
            is_admin,
            &existing_resource_ids,
            new_occurrences,
        )
        .await?;

        db::validate_occurrence_restrictions(
            &auth_state.pool,
            auth_user.id,
            is_admin,
            new_occurrences,
        )
        .await?;
    }

    let reservation = db::update(&auth_state.pool, id, payload, !is_admin).await?;

    // Notify on confirmation and cancellation. Falling back to pending (e.g. after
    // an edit that needs re-approval) is deliberately silent.
    if reservation.reservation.status != existing.reservation.status {
        let template = match reservation.reservation.status {
            ReservationStatus::Confirmed => Some(EmailTemplateKey::ReservationConfirmed),
            ReservationStatus::Cancelled => Some(EmailTemplateKey::ReservationCancelled),
            ReservationStatus::Pending => None,
        };
        if let Some(key) = template {
            notify::spawn_reservation_email(&auth_state.pool, &auth_state.config, key, id);
        }
    }

    let sanitized = sanitize_reservation_for_role(reservation, is_admin, Some(auth_user.id));

    Ok(Json(sanitized))
}

#[utoipa::path(
    post,
    path = "/reservations/{id}/cancel",
    tag = "Reservations",
    security(("bearer_auth" = [])),
    params(
        ("id" = Uuid, Path, description = "Reservation UUID")
    ),
    request_body = CancelReservationPayload,
    responses(
        (status = 200, description = "Reservation cancelled", body = ReservationWithOccurrences),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Forbidden - Only the owner or an admin can cancel"),
        (status = 404, description = "Reservation not found"),
        (status = 409, description = "Already cancelled, or imported from Outlook")
    )
)]
#[tracing::instrument(skip(auth_state, auth_user, payload))]
pub async fn cancel_reservation(
    State(auth_state): State<AuthState>,
    Path(id): Path<Uuid>,
    auth_user: AuthUser,
    payload: Option<Json<CancelReservationPayload>>,
) -> Result<Json<ReservationWithOccurrences>, AppError> {
    let payload = payload.map(|Json(p)| p).unwrap_or_default();
    payload.validate()?;

    let is_admin = auth_user.role == Role::Admin;
    let existing = db::find_by_id(&auth_state.pool, id, true).await?;

    if existing.reservation.source == "outlook" {
        return Err(AppError::Conflict(
            "Tämä varaus tulee Outlookista. Peru se Outlookissa.".to_string(),
        ));
    }
    if !is_admin && existing.reservation.user_id != auth_user.id {
        return Err(AppError::Forbidden(
            "Et voi perua toisen käyttäjän varausta.".to_string(),
        ));
    }

    // Owners withdraw round applications only while the application window is open
    if !is_admin && let Some(round_id) = existing.reservation.round_id {
        let round = crate::domains::rounds::db::find(&auth_state.pool, round_id).await?;
        if round.status == crate::domains::rounds::models::RoundStatus::Active {
            crate::domains::rounds::db::ensure_window_open(&auth_state.pool, round_id).await?;
        }
    }

    let reservation = db::cancel(&auth_state.pool, id, auth_user.id, payload.reason).await?;

    notify::spawn_reservation_email(
        &auth_state.pool,
        &auth_state.config,
        EmailTemplateKey::ReservationCancelled,
        id,
    );

    Ok(Json(sanitize_reservation_for_role(
        reservation,
        is_admin,
        Some(auth_user.id),
    )))
}

#[utoipa::path(
    post,
    path = "/reservations/{id}/split",
    tag = "Reservations",
    security(("bearer_auth" = [])),
    params(
        ("id" = Uuid, Path, description = "Reservation UUID")
    ),
    request_body = SplitReservationPayload,
    responses(
        (status = 201, description = "The new reservation holding the split-off occurrences", body = ReservationWithOccurrences),
        (status = 400, description = "Occurrences don't belong to the reservation, or would leave it empty"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Forbidden - Only the owner or an admin can split"),
        (status = 404, description = "Reservation not found"),
        (status = 409, description = "Imported from Outlook"),
        (status = 422, description = "Validation error")
    )
)]
#[tracing::instrument(skip(auth_state, auth_user, payload))]
pub async fn split_reservation(
    State(auth_state): State<AuthState>,
    Path(id): Path<Uuid>,
    auth_user: AuthUser,
    Json(payload): Json<SplitReservationPayload>,
) -> Result<(StatusCode, Json<ReservationWithOccurrences>), AppError> {
    payload.validate()?;

    let is_admin = auth_user.role == Role::Admin;
    let existing = db::find_by_id(&auth_state.pool, id, true).await?;

    if existing.reservation.source == "outlook" {
        return Err(AppError::Conflict(
            "Tämä varaus tulee Outlookista. Muokkaa sitä Outlookissa.".to_string(),
        ));
    }
    if !is_admin {
        if existing.reservation.user_id != auth_user.id {
            return Err(AppError::Forbidden(
                "Et voi muokata toisen käyttäjän varausta.".to_string(),
            ));
        }
        if existing.reservation.status == ReservationStatus::Cancelled {
            return Err(AppError::Forbidden(
                "Peruttua varausta voi muokata vain ylläpitäjä.".to_string(),
            ));
        }
    }

    let new_reservation =
        db::split(&auth_state.pool, id, payload.occurrence_ids, payload.rrule).await?;

    let sanitized = sanitize_reservation_for_role(new_reservation, is_admin, Some(auth_user.id));

    Ok((StatusCode::CREATED, Json(sanitized)))
}

#[utoipa::path(
    delete,
    path = "/reservations/{id}",
    tag = "Reservations",
    security(("bearer_auth" = [])),
    params(
        ("id" = Uuid, Path, description = "Reservation UUID")
    ),
    responses(
        (status = 204, description = "Reservation soft-deleted successfully"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Forbidden - Admin access required"),
        (status = 404, description = "Reservation not found")
    )
)]
#[tracing::instrument(skip(auth_state, _admin))]
pub async fn delete_reservation(
    State(auth_state): State<AuthState>,
    Path(id): Path<Uuid>,
    _admin: RequireAdmin,
) -> Result<StatusCode, AppError> {
    let existing = db::find_by_id(&auth_state.pool, id, true).await?;
    if existing.reservation.source == "outlook" {
        return Err(AppError::Conflict(
            "Tämä varaus tulee Outlookista. Poista se Outlookissa.".to_string(),
        ));
    }

    db::soft_delete(&auth_state.pool, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/reservations/batch-import",
    tag = "Reservations",
    security(("bearer_auth" = [])),
    request_body = [PortableReservationImport],
    responses(
        (status = 200, description = "Batch import complete", body = BatchImportReport),
        (status = 400, description = "Unknown resource name or invalid data"),
        (status = 403, description = "Admin required")
    )
)]
#[tracing::instrument(skip(auth_state, admin))]
pub async fn batch_import_reservations(
    State(auth_state): State<AuthState>,
    RequireAdmin(admin): RequireAdmin,
    Json(payload): Json<Vec<super::models::PortableReservationImport>>,
) -> Result<Json<super::models::BatchImportReport>, AppError> {
    let report = db::batch_import(&auth_state.pool, admin.id, payload).await?;
    Ok(Json(report))
}
