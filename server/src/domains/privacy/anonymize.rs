//! Anonymizing an account (GDPR erasure) and clearing single stored fields.
//!
//! Anonymizing is irreversible: the account's name, email, contact details and password are
//! overwritten in place and nothing is kept elsewhere. Its bookings, feedback and answers stay
//! for statistics under the placeholder name, but bookings still ahead are cancelled (a series
//! that has started keeps its past times). Sign-in data is deleted. Free text that may name the
//! person is not touched automatically; the admin clears it field by field from the search.

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::models::{
    ANONYMIZED_CANCEL_REASON, AnonymizeResult, BookingRef, CLEARED_TEXT, MentionSource,
    anonymized_email, anonymized_name,
};
use crate::{
    domains::{auth::password::hash_password, reservations::db as reservations_db},
    errors::AppError,
};

/// Anonymizes the account `id` on behalf of the admin `admin_id`. `confirm_email` must be the
/// account's current email. Everything happens in one transaction.
pub async fn anonymize(
    pool: &PgPool,
    id: Uuid,
    admin_id: Uuid,
    confirm_email: &str,
    now: DateTime<Utc>,
) -> Result<AnonymizeResult, AppError> {
    let mut tx = pool.begin().await?;

    let user = lock_account(&mut tx, id).await?.ok_or(AppError::NotFound)?;
    if id == admin_id {
        return Err(AppError::BadRequest(
            "Omaa tiliä ei voi anonymisoida.".to_string(),
        ));
    }
    if user.anonymized_at.is_some() {
        return Err(AppError::Conflict(
            "Käyttäjä on jo anonymisoitu.".to_string(),
        ));
    }
    if user.role == "admin" {
        return Err(AppError::BadRequest(
            "Ylläpitäjää ei voi anonymisoida. Muuta ensin rooli tavalliseksi käyttäjäksi."
                .to_string(),
        ));
    }
    if !confirm_email.trim().eq_ignore_ascii_case(user.email.trim()) {
        return Err(AppError::BadRequest(
            "Vahvistukseksi kirjoitettu sähköposti ei vastaa käyttäjän sähköpostia.".to_string(),
        ));
    }

    let result = anonymize_locked(&mut tx, id, &user.email, Some(admin_id), now).await?;
    tx.commit().await?;
    Ok(result)
}

/// The account row, locked for the rest of the transaction
pub(crate) struct LockedAccount {
    pub email: String,
    pub role: String,
    pub anonymized_at: Option<DateTime<Utc>>,
    pub deleted_at: Option<DateTime<Utc>>,
    pub last_seen_at: DateTime<Utc>,
    pub inactivity_warned_at: Option<DateTime<Utc>>,
}

pub(crate) async fn lock_account(
    conn: &mut PgConnection,
    id: Uuid,
) -> Result<Option<LockedAccount>, AppError> {
    Ok(sqlx::query_as!(
        LockedAccount,
        r#"
        SELECT email, role::text AS "role!", anonymized_at, deleted_at, last_seen_at,
               inactivity_warned_at
        FROM users WHERE id = $1
        FOR UPDATE
        "#,
        id
    )
    .fetch_optional(&mut *conn)
    .await?)
}

/// Anonymizes the account `id` (whose current email is `email`) inside the caller's
/// transaction, after the caller has locked the row and checked that it may be anonymized.
/// `cancelled_by` is recorded on the bookings this cancels: the admin, or `None` when the
/// system does it.
pub(crate) async fn anonymize_locked(
    tx: &mut PgConnection,
    id: Uuid,
    email: &str,
    cancelled_by: Option<Uuid>,
    now: DateTime<Utc>,
) -> Result<AnonymizeResult, AppError> {
    let mut result = AnonymizeResult::default();

    // Bookings still ahead: cancel them, splitting off the remaining times of a series that
    // has already started. A time that has started counts as past.
    let upcoming = sqlx::query!(
        r#"
        SELECT r.id, r.title, r.source,
            COALESCE(array_agg(o.id) FILTER (WHERE o.start_time > $2), '{}') AS "ahead!",
            COUNT(*) FILTER (WHERE o.start_time <= $2) AS "started!"
        FROM reservations r
        JOIN occurrences o ON o.reservation_id = r.id
        WHERE r.user_id = $1 AND r.deleted_at IS NULL AND r.status <> 'cancelled'
        GROUP BY r.id
        HAVING COUNT(*) FILTER (WHERE o.start_time > $2) > 0
        ORDER BY MIN(o.start_time)
        "#,
        id,
        now
    )
    .fetch_all(&mut *tx)
    .await?;
    for booking in upcoming {
        // Outlook owns these; cancelling here would be undone by the next sync
        if booking.source == "outlook" {
            result.outlook_bookings.push(BookingRef {
                id: booking.id,
                title: booking.title,
            });
            continue;
        }
        let to_cancel = if booking.started == 0 {
            booking.id
        } else {
            reservations_db::split_in_tx(&mut *tx, booking.id, booking.ahead, None).await?
        };
        reservations_db::cancel_in_tx(
            &mut *tx,
            to_cancel,
            cancelled_by,
            Some(ANONYMIZED_CANCEL_REASON.to_string()),
        )
        .await?;
        result.cancelled_bookings += 1;
    }

    // Contact details: on the account's own bookings (after the splits, so the copies are
    // cleared too), and on other people's bookings that name the account's email
    result.own_bookings_cleared = sqlx::query!(
        r#"
        UPDATE reservations
        SET contact_person = NULL, contact_email = NULL, contact_phone = NULL,
            message_to_admins = NULL
        WHERE user_id = $1
          AND (contact_person IS NOT NULL OR contact_email IS NOT NULL
               OR contact_phone IS NOT NULL OR message_to_admins IS NOT NULL)
        "#,
        id
    )
    .execute(&mut *tx)
    .await?
    .rows_affected() as i64;
    result.other_bookings_cleared = sqlx::query!(
        r#"
        UPDATE reservations
        SET contact_person = NULL, contact_email = NULL, contact_phone = NULL
        WHERE user_id <> $1 AND LOWER(contact_email) = LOWER($2)
        "#,
        id,
        email
    )
    .execute(&mut *tx)
    .await?
    .rows_affected() as i64;

    sqlx::query!(
        // No address, so no reply either (a reply needs an address)
        "UPDATE bug_reports SET reply_email = NULL, wants_reply = false, user_agent = NULL \
         WHERE user_id = $1",
        id
    )
    .execute(&mut *tx)
    .await?;

    // Sign-in data and links
    result.sessions_ended = sqlx::query_scalar!(
        r#"
        WITH deleted AS (DELETE FROM refresh_tokens WHERE user_id = $1 RETURNING session_id)
        SELECT COUNT(DISTINCT session_id) AS "n!" FROM deleted
        "#,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query!("DELETE FROM calendar_feeds WHERE user_id = $1", id)
        .execute(&mut *tx)
        .await?;
    sqlx::query!(
        "DELETE FROM email_log WHERE user_id = $1 OR recipient = LOWER($2)",
        id,
        email
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!("DELETE FROM email_blocks WHERE email = LOWER($1)", email)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("DELETE FROM news_reads WHERE user_id = $1", id)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("DELETE FROM moderators WHERE user_id = $1", id)
        .execute(&mut *tx)
        .await?;
    sqlx::query!(
        "DELETE FROM otp_codes WHERE LOWER(email) = LOWER($1)",
        email
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "DELETE FROM otp_fails WHERE LOWER(email) = LOWER($1)",
        email
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "DELETE FROM auth_attempts WHERE LOWER(key) = LOWER($1) OR key = $2",
        email,
        id.to_string()
    )
    .execute(&mut *tx)
    .await?;

    // The account itself, last. The password becomes the hash of a secret nobody knows.
    let password_hash = hash_password(&Uuid::new_v4().to_string())?;
    sqlx::query!(
        r#"
        UPDATE users
        SET name = $2, email = $3, password_hash = $4,
            default_contact_person = NULL, default_contact_email = NULL,
            default_contact_phone = NULL, profile_reviewed_at = NULL,
            deleted_at = COALESCE(deleted_at, $5), anonymized_at = $5
        WHERE id = $1
        "#,
        id,
        anonymized_name(id),
        anonymized_email(id),
        password_hash,
        now
    )
    .execute(&mut *tx)
    .await?;

    Ok(result)
}

/// The statement that clears one allowed field: NULL for optional columns, a marker for
/// required ones. `None` for anything not on the list. The SQL is fixed text, never built from
/// the request.
fn clear_statement(source: MentionSource, field: &str) -> Option<&'static str> {
    use MentionSource::*;
    Some(match (source, field) {
        (Reservation, "title") => "UPDATE reservations SET title = $2 WHERE id = $1",
        (Reservation, "description") => "UPDATE reservations SET description = NULL WHERE id = $1",
        (Reservation, "description_rich") => {
            "UPDATE reservations SET description_rich = NULL WHERE id = $1"
        }
        (Reservation, "message_to_admins") => {
            "UPDATE reservations SET message_to_admins = NULL WHERE id = $1"
        }
        (Reservation, "admin_notes") => "UPDATE reservations SET admin_notes = NULL WHERE id = $1",
        (Reservation, "cancel_reason") => {
            "UPDATE reservations SET cancel_reason = NULL WHERE id = $1"
        }
        (Reservation, "contact_person") => {
            "UPDATE reservations SET contact_person = NULL WHERE id = $1"
        }
        (Reservation, "contact_email") => {
            "UPDATE reservations SET contact_email = NULL WHERE id = $1"
        }
        (Reservation, "contact_phone") => {
            "UPDATE reservations SET contact_phone = NULL WHERE id = $1"
        }
        (ReservationFeedback, "issue_description") => {
            "UPDATE reservation_feedback SET issue_description = NULL WHERE id = $1"
        }
        (ReservationFeedback, "damage_description") => {
            "UPDATE reservation_feedback SET damage_description = NULL WHERE id = $1"
        }
        (ReservationFeedback, "comments") => {
            "UPDATE reservation_feedback SET comments = NULL WHERE id = $1"
        }
        (ReservationFeedback, "admin_notes") => {
            "UPDATE reservation_feedback SET admin_notes = NULL WHERE id = $1"
        }
        (SurveyResponse, "feedback") => "UPDATE survey_responses SET feedback = NULL WHERE id = $1",
        (SurveyResponse, "suggestions") => {
            "UPDATE survey_responses SET suggestions = NULL WHERE id = $1"
        }
        (SurveyResponse, "admin_notes") => {
            "UPDATE survey_responses SET admin_notes = NULL WHERE id = $1"
        }
        (BugReport, "message") => "UPDATE bug_reports SET message = $2 WHERE id = $1",
        (BugReport, "reply_email") => {
            "UPDATE bug_reports SET reply_email = NULL, wants_reply = false WHERE id = $1"
        }
        (BugReport, "admin_notes") => "UPDATE bug_reports SET admin_notes = NULL WHERE id = $1",
        (BugReport, "context") => "UPDATE bug_reports SET context = '{}' WHERE id = $1",
        (OutlookSyncLog, "subject") => "UPDATE outlook_sync_log SET subject = NULL WHERE id = $1",
        (OutlookSyncLog, "detail") => "UPDATE outlook_sync_log SET detail = NULL WHERE id = $1",
        _ => return None,
    })
}

/// Clears one stored field found by the person data search
pub async fn clear_field(
    pool: &PgPool,
    source: MentionSource,
    id: Uuid,
    field: &str,
) -> Result<(), AppError> {
    let statement = clear_statement(source, field)
        .ok_or_else(|| AppError::BadRequest(format!("Field {field} can't be cleared here.")))?;
    let mut query = sqlx::query(statement).bind(id);
    if statement.contains("$2") {
        query = query.bind(CLEARED_TEXT);
    }
    if query.execute(pool).await?.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_listed_fields_can_be_cleared() {
        assert!(clear_statement(MentionSource::Reservation, "contact_email").is_some());
        assert!(clear_statement(MentionSource::BugReport, "context").is_some());
        assert!(clear_statement(MentionSource::Reservation, "user_id").is_none());
        assert!(clear_statement(MentionSource::Reservation, "status").is_none());
        assert!(clear_statement(MentionSource::SurveyResponse, "message").is_none());
        assert!(clear_statement(MentionSource::Reservation, "title; DROP TABLE users").is_none());
    }

    #[test]
    fn placeholders_identify_nobody() {
        let id = Uuid::parse_str("3f2a9c10-0000-4000-8000-000000000001").unwrap();
        assert_eq!(anonymized_name(id), "Poistettu käyttäjä 3f2a9c");
        assert_eq!(
            anonymized_email(id),
            "anonymized-3f2a9c10-0000-4000-8000-000000000001@anonymized.invalid"
        );
        assert!(crate::utils::mail::is_undeliverable(&anonymized_email(id)));
    }
}
