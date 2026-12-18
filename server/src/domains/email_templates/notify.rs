//! Sends reservation notification emails from the stored templates.

use chrono::{DateTime, Datelike, Utc, Weekday};
use chrono_tz::Europe::Helsinki;
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    db,
    models::EmailTemplateKey,
    render::{self, Variables},
};
use crate::{
    config::Config,
    domains::email_log,
    domains::reservations::{
        db as reservations_db,
        models::{Occurrence, ReservationStatus, ReservationWithOccurrences},
    },
    errors::AppError,
    utils::lang::normalize_language,
};

/// Queues a notification for a reservation without delaying or failing the request.
pub fn spawn_reservation_email(
    pool: &PgPool,
    config: &Config,
    key: EmailTemplateKey,
    reservation_id: Uuid,
) {
    if config.smtp_host.is_none() {
        tracing::debug!("SMTP_HOST not set, skipping {} email", key.as_str());
        return;
    }

    let (pool, config) = (pool.clone(), config.clone());
    tokio::spawn(async move {
        if let Err(err) = send_reservation_email(&pool, &config, key, reservation_id).await {
            tracing::error!(
                "Failed to send {} email for reservation {reservation_id}: {err}",
                key.as_str()
            );
        }
    });
}

async fn send_reservation_email(
    pool: &PgPool,
    config: &Config,
    key: EmailTemplateKey,
    reservation_id: Uuid,
) -> Result<(), AppError> {
    let reservation = reservations_db::find_by_id(pool, reservation_id, true).await?;

    let recipient = sqlx::query!(
        r#"SELECT name, email, language FROM users WHERE id = $1 AND deleted_at IS NULL"#,
        reservation.reservation.user_id
    )
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)?;

    let lang = normalize_language(&recipient.language);
    let vars = reservation_variables(pool, config, &reservation, &recipient.name, lang).await?;

    // The account holder always gets the mail; the contact person is copied in.
    let cc = reservation
        .reservation
        .contact_email
        .as_deref()
        .map(str::trim)
        .filter(|cc| !cc.is_empty() && !cc.eq_ignore_ascii_case(&recipient.email));
    // Unless the contact's own account has turned copies off
    let cc = match cc {
        Some(cc) if wants_contact_copies(pool, cc).await? => Some(cc),
        _ => None,
    };

    let about = (Some(reservation.reservation.user_id), Some(reservation_id));
    deliver(pool, config, key, lang, &recipient.email, cc, &vars, about).await
}

/// Whether an address named as a booking's contact gets copies: yes, unless it is an
/// account's email and that account has turned them off
async fn wants_contact_copies(pool: &PgPool, email: &str) -> Result<bool, AppError> {
    let opted_out = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM users
            WHERE lower(email) = lower($1) AND deleted_at IS NULL AND NOT email_contact_copies
        ) AS "opted_out!"
        "#,
        email
    )
    .fetch_one(pool)
    .await?;
    Ok(!opted_out)
}

/// Queues the welcome email for a newly created user without blocking the request.
pub fn spawn_welcome_email(pool: &PgPool, config: &Config, user_id: Uuid) {
    if config.smtp_host.is_none() {
        tracing::debug!("SMTP_HOST not set, skipping welcome email");
        return;
    }

    let (pool, config) = (pool.clone(), config.clone());
    tokio::spawn(async move {
        if let Err(err) = send_welcome_email(&pool, &config, user_id).await {
            tracing::error!("Failed to send welcome email to user {user_id}: {err}");
        }
    });
}

async fn send_welcome_email(pool: &PgPool, config: &Config, user_id: Uuid) -> Result<(), AppError> {
    let user = sqlx::query!(
        r#"SELECT name, email, language FROM users WHERE id = $1 AND deleted_at IS NULL"#,
        user_id
    )
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)?;

    let lang = normalize_language(&user.language);
    let vars = Variables::from([
        ("user_name", user.name.clone()),
        ("email", user.email.clone()),
        ("app_name", config.app_name.clone()),
        (
            "app_url",
            config.app_base_url.trim_end_matches('/').to_string(),
        ),
    ]);

    deliver(
        pool,
        config,
        EmailTemplateKey::UserWelcome,
        lang,
        &user.email,
        None,
        &vars,
        (Some(user_id), None),
    )
    .await
}

/// Sends the "how did it go?" email for one post-reservation feedback request: the booking's
/// resources at that time, with a link that opens the feedback form. Awaited by the scheduler,
/// which has already marked the request as emailed.
pub async fn send_feedback_request(
    pool: &PgPool,
    config: &Config,
    feedback_id: Uuid,
) -> Result<(), AppError> {
    let request = sqlx::query!(
        r#"
        SELECT f.reservation_id, f.start_time, r.title, u.id AS "user_id!",
               u.name AS "user_name!", u.email AS "email!", u.language AS "language!"
        FROM reservation_feedback f
        JOIN reservations r ON r.id = f.reservation_id
        JOIN users u ON u.id = f.user_id AND u.deleted_at IS NULL
        WHERE f.id = $1
        "#,
        feedback_id
    )
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)?;

    let lang = normalize_language(&request.language);
    let occurrences =
        booking_occurrences(pool, request.reservation_id, request.start_time, lang).await?;

    let base = config.app_base_url.trim_end_matches('/');
    let vars = Variables::from([
        ("app_name", config.app_name.clone()),
        ("user_name", request.user_name),
        ("title", request.title),
        ("occurrences", occurrences),
        (
            "date",
            format_moment(Utc::now() + chrono::Duration::days(30), lang).0,
        ),
        (
            "feedback_url",
            format!(
                "{base}/reservations/{}?feedback={feedback_id}",
                request.reservation_id
            ),
        ),
    ]);

    deliver(
        pool,
        config,
        EmailTemplateKey::ReservationFeedbackRequest,
        lang,
        &request.email,
        None,
        &vars,
        (Some(request.user_id), Some(request.reservation_id)),
    )
    .await
}

/// Sends the reminder for one booking (the reservation's occurrences starting at
/// `start_time`) to the reservation's owner only, with a link to the reservation. Awaited by
/// the reminder scheduler, which has already recorded the booking as reminded.
pub async fn send_reminder(
    pool: &PgPool,
    config: &Config,
    reservation_id: Uuid,
    start_time: DateTime<Utc>,
) -> Result<(), AppError> {
    let booking = sqlx::query!(
        r#"
        SELECT r.title, u.id AS user_id, u.name, u.email, u.language
        FROM reservations r
        JOIN users u ON u.id = r.user_id AND u.deleted_at IS NULL
        WHERE r.id = $1
        "#,
        reservation_id
    )
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)?;

    let lang = normalize_language(&booking.language);
    let occurrences = booking_occurrences(pool, reservation_id, start_time, lang).await?;
    let base = config.app_base_url.trim_end_matches('/');
    let vars = Variables::from([
        ("app_name", config.app_name.clone()),
        ("user_name", booking.name),
        ("title", booking.title),
        ("occurrences", occurrences),
        (
            "reservation_url",
            format!("{base}/reservations/{reservation_id}"),
        ),
    ]);

    deliver(
        pool,
        config,
        EmailTemplateKey::ReservationReminder,
        lang,
        &booking.email,
        None,
        &vars,
        (Some(booking.user_id), Some(reservation_id)),
    )
    .await
}

/// Warns the account `user_id` that it will be anonymized at `anonymize_at` unless the user
/// signs in. Sent whatever the user's email preferences say: it is a notice, not a reminder.
/// Awaited by the inactivity run, which has already recorded the warning.
pub async fn send_inactivity_warning(
    pool: &PgPool,
    config: &Config,
    user_id: Uuid,
    anonymize_at: DateTime<Utc>,
) -> Result<(), AppError> {
    let user = sqlx::query!(
        r#"SELECT name, email, language FROM users WHERE id = $1 AND deleted_at IS NULL"#,
        user_id
    )
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)?;

    let lang = normalize_language(&user.language);
    let vars = Variables::from([
        ("app_name", config.app_name.clone()),
        ("user_name", user.name),
        ("email", user.email.clone()),
        (
            "app_url",
            config.app_base_url.trim_end_matches('/').to_string(),
        ),
        ("date", format_moment(anonymize_at, lang).0),
    ]);

    deliver(
        pool,
        config,
        EmailTemplateKey::AccountInactivityWarning,
        lang,
        &user.email,
        None,
        &vars,
        (Some(user_id), None),
    )
    .await
}

/// One booking's lines for `{{occurrences}}`: the reservation's occurrences that start at
/// `start_time`, one per resource
async fn booking_occurrences(
    pool: &PgPool,
    reservation_id: Uuid,
    start_time: DateTime<Utc>,
    lang: &str,
) -> Result<String, AppError> {
    let lines = sqlx::query!(
        r#"
        SELECT o.id, o.reservation_id, o.resource_id, o.start_time, o.end_time, o.created_at,
               res.name AS resource_name
        FROM occurrences o
        JOIN resources res ON res.id = o.resource_id
        WHERE o.reservation_id = $1 AND o.start_time = $2
        ORDER BY res.name
        "#,
        reservation_id,
        start_time,
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|row| {
        let occurrence = Occurrence {
            id: row.id,
            reservation_id: row.reservation_id,
            resource_id: row.resource_id,
            start_time: row.start_time,
            end_time: row.end_time,
            created_at: row.created_at,
        };
        format_occurrence(&occurrence, &row.resource_name, lang)
    })
    .collect::<Vec<_>>()
    .join("\n");
    Ok(lines)
}

/// Renders the stored (or default) template for `lang` and sends it.
#[allow(clippy::too_many_arguments)]
async fn deliver(
    pool: &PgPool,
    config: &Config,
    key: EmailTemplateKey,
    lang: &str,
    to: &str,
    cc: Option<&str>,
    vars: &Variables,
    about: (Option<Uuid>, Option<Uuid>),
) -> Result<(), AppError> {
    let template = db::get(pool, key).await?;
    let (subject, body) = db::pick_language(&template, lang)
        .ok_or_else(|| AppError::InternalServerError("Email template is empty".to_string()))?;

    let rendered = render::render(&body, vars);

    let (user_id, reservation_id) = about;
    let meta = email_log::Outgoing {
        kind: key.as_str(),
        user_id,
        reservation_id,
    };
    email_log::send(
        pool,
        config,
        meta,
        to,
        cc,
        &render::substitute(&subject, vars),
        rendered.html,
        rendered.text,
    )
    .await
}

async fn reservation_variables(
    pool: &PgPool,
    config: &Config,
    reservation: &ReservationWithOccurrences,
    user_name: &str,
    lang: &str,
) -> Result<Variables, AppError> {
    let resource_ids: Vec<Uuid> = reservation
        .occurrences
        .iter()
        .map(|occurrence| occurrence.resource_id)
        .collect();
    let resources = sqlx::query!(
        r#"SELECT id, name FROM resources WHERE id = ANY($1)"#,
        &resource_ids
    )
    .fetch_all(pool)
    .await?;

    let occurrences = reservation
        .occurrences
        .iter()
        .map(|occurrence| {
            let resource = resources
                .iter()
                .find(|resource| resource.id == occurrence.resource_id)
                .map(|resource| resource.name.as_str())
                .unwrap_or_default();
            format_occurrence(occurrence, resource, lang)
        })
        .collect::<Vec<_>>()
        .join("\n");

    let base = config.app_base_url.trim_end_matches('/');

    Ok(Variables::from([
        ("app_name", config.app_name.clone()),
        ("user_name", user_name.to_string()),
        ("title", reservation.reservation.title.clone()),
        (
            "status",
            status_label(reservation.reservation.status, lang).to_string(),
        ),
        (
            "contact_person",
            reservation
                .reservation
                .contact_person
                .clone()
                .unwrap_or_default(),
        ),
        ("occurrences", occurrences),
        (
            "reservation_url",
            format!("{base}/reservations/{}", reservation.reservation.id),
        ),
        (
            "cancel_reason",
            reservation
                .reservation
                .cancel_reason
                .as_deref()
                .map(|reason| format!("{}: {reason}", reason_label(lang)))
                .unwrap_or_default(),
        ),
    ]))
}

/// Example values for previews and test sends.
pub fn sample_variables(config: &Config, lang: &str) -> Variables {
    let start = Utc::now() + chrono::Duration::days(7);
    let occurrence = Occurrence {
        id: Uuid::nil(),
        reservation_id: Uuid::nil(),
        resource_id: Uuid::nil(),
        start_time: start,
        end_time: start + chrono::Duration::hours(2),
        created_at: start,
    };
    let base = config.app_base_url.trim_end_matches('/');

    Variables::from([
        ("user_name", "Matti Meikäläinen".to_string()),
        ("app_name", config.app_name.clone()),
        ("email", "matti@example.com".to_string()),
        ("app_url", base.to_string()),
        ("title", "Kokous".to_string()),
        (
            "status",
            status_label(ReservationStatus::Confirmed, lang).to_string(),
        ),
        ("contact_person", "Maija Meikäläinen".to_string()),
        (
            "occurrences",
            format_occurrence(&occurrence, "Kerhohuone", lang),
        ),
        (
            "reservation_url",
            format!("{base}/reservations/00000000-0000-0000-0000-000000000000"),
        ),
        (
            "cancel_reason",
            format!("{}: Tilaisuus peruttiin", reason_label(lang)),
        ),
        (
            "feedback_url",
            format!(
                "{base}/reservations/00000000-0000-0000-0000-000000000000?feedback=00000000-0000-0000-0000-000000000000"
            ),
        ),
    ])
}

fn reason_label(lang: &str) -> &'static str {
    match lang {
        "sv" => "Orsak",
        "en" => "Reason",
        _ => "Syy",
    }
}

fn status_label(status: ReservationStatus, lang: &str) -> &'static str {
    match (lang, status) {
        ("sv", ReservationStatus::Pending) => "Väntar på godkännande",
        ("sv", ReservationStatus::Confirmed) => "Bekräftad",
        ("sv", ReservationStatus::Cancelled) => "Avbokad",
        ("en", ReservationStatus::Pending) => "Pending",
        ("en", ReservationStatus::Confirmed) => "Confirmed",
        ("en", ReservationStatus::Cancelled) => "Cancelled",
        (_, ReservationStatus::Pending) => "Odottaa hyväksyntää",
        (_, ReservationStatus::Confirmed) => "Vahvistettu",
        (_, ReservationStatus::Cancelled) => "Peruttu",
    }
}

fn weekday_label(weekday: Weekday, lang: &str) -> &'static str {
    let names = match lang {
        "sv" => ["mån", "tis", "ons", "tors", "fre", "lör", "sön"],
        "en" => ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
        _ => ["ma", "ti", "ke", "to", "pe", "la", "su"],
    };
    names[weekday.num_days_from_monday() as usize]
}

fn format_moment(moment: DateTime<Utc>, lang: &str) -> (String, String) {
    let local = moment.with_timezone(&Helsinki);
    (
        format!(
            "{} {}.{}.{}",
            weekday_label(local.weekday(), lang),
            local.day(),
            local.month(),
            local.year()
        ),
        local.format("%H:%M").to_string(),
    )
}

/// e.g. `ma 5.10.2026 12:00–14:00, Kerhohuone` (times in Finnish local time).
fn format_occurrence(occurrence: &Occurrence, resource: &str, lang: &str) -> String {
    let (start_date, start_time) = format_moment(occurrence.start_time, lang);
    let (end_date, end_time) = format_moment(occurrence.end_time, lang);

    let when = if start_date == end_date {
        format!("{start_date} {start_time}–{end_time}")
    } else {
        format!("{start_date} {start_time} – {end_date} {end_time}")
    };

    if resource.is_empty() {
        when
    } else {
        format!("{when}, {resource}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[sqlx::test]
    async fn contact_copies_stop_only_for_accounts_that_turned_them_off(pool: PgPool) {
        sqlx::query(
            "INSERT INTO users (name, email, password_hash, email_contact_copies) VALUES \
             ('Off', 'off@example.test', 'x', false), ('On', 'on@example.test', 'x', true)",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(
            !wants_contact_copies(&pool, "Off@Example.test")
                .await
                .unwrap()
        );
        assert!(
            wants_contact_copies(&pool, "on@example.test")
                .await
                .unwrap()
        );
        // An address with no account always gets them
        assert!(
            wants_contact_copies(&pool, "someone@example.test")
                .await
                .unwrap()
        );
    }

    #[test]
    fn test_format_occurrence_uses_finnish_local_time() {
        let occurrence = Occurrence {
            id: Uuid::nil(),
            reservation_id: Uuid::nil(),
            resource_id: Uuid::nil(),
            // 09:00 UTC is 12:00 in Helsinki during summer time
            start_time: Utc.with_ymd_and_hms(2026, 10, 5, 9, 0, 0).unwrap(),
            end_time: Utc.with_ymd_and_hms(2026, 10, 5, 11, 0, 0).unwrap(),
            created_at: Utc::now(),
        };
        assert_eq!(
            format_occurrence(&occurrence, "Kerhohuone", "fi"),
            "ma 5.10.2026 12:00–14:00, Kerhohuone"
        );
        assert_eq!(
            format_occurrence(&occurrence, "", "en"),
            "Mon 5.10.2026 12:00–14:00"
        );
    }
}
