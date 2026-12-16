use crate::config::{Config, SmtpTls};
use crate::errors::AppError;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, MultiPart},
    transport::smtp::authentication::Credentials,
};

fn otp_html(otp_code: &str) -> String {
    format!(
        r#"
        <div style="font-family: monospace; padding: 20px; background-color: #f5f5f4; border-radius: 8px;">
            <h2 style="color: #1c1917;">Kirjautumiskoodisi</h2>
            <p style="color: #44403c; font-size: 14px;">Käytä alla olevaa kertakäyttökoodia kirjautuaksesi varauskalenteriin:</p>
            <div style="font-size: 28px; font-weight: bold; letter-spacing: 4px; color: #6b21a8; padding: 12px 0;">
                {otp_code}
            </div>
            <p style="color: #78716c; font-size: 12px;">Koodi on voimassa 10 minuuttia. Jos et pyytänyt tätä koodia, voit jättää tämän viestin huomiotta.</p>
        </div>
        "#
    )
}

fn build_transport(config: &Config) -> Result<AsyncSmtpTransport<Tokio1Executor>, AppError> {
    let host = config
        .smtp_host
        .as_deref()
        .ok_or_else(|| AppError::InternalServerError("SMTP_HOST puuttuu.".to_string()))?;

    let builder = match config.smtp_tls {
        SmtpTls::Starttls => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host),
        SmtpTls::Tls => AsyncSmtpTransport::<Tokio1Executor>::relay(host),
        SmtpTls::None => Ok(AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(
            host,
        )),
    }
    .map_err(|e| {
        tracing::error!("SMTP transport error: {e}");
        AppError::InternalServerError("Sähköpostipalvelun asetukset ovat virheelliset.".to_string())
    })?
    .port(config.smtp_port);

    let builder = match (&config.smtp_username, &config.smtp_password) {
        (Some(user), Some(pass)) => {
            builder.credentials(Credentials::new(user.clone(), pass.clone()))
        }
        _ => builder,
    };

    Ok(builder.build())
}

/// Addresses under the reserved `.invalid` top-level domain (RFC 2606), which can never be
/// delivered. Anonymized accounts get one, so nothing is ever sent to them.
pub fn is_undeliverable(email: &str) -> bool {
    let address = email.trim().trim_end_matches('>').to_ascii_lowercase();
    match address.rsplit_once('@') {
        Some((_, domain)) => domain == "invalid" || domain.ends_with(".invalid"),
        None => false,
    }
}

/// Sends one message with HTML and plain-text alternatives. Undeliverable recipients
/// ([`is_undeliverable`]) are skipped, and an undeliverable cc is dropped.
pub async fn send_email(
    config: &Config,
    to_email: &str,
    cc_email: Option<&str>,
    subject: &str,
    html: String,
    text: String,
) -> Result<(), AppError> {
    let invalid = |what: &str, e: &dyn std::fmt::Display| {
        tracing::error!("Invalid {what} for email: {e}");
        AppError::InternalServerError("Sähköpostin lähetys epäonnistui.".to_string())
    };

    if is_undeliverable(to_email) {
        tracing::info!("Not sending \"{subject}\" to an undeliverable address");
        return Ok(());
    }
    let cc_email = cc_email.filter(|cc| !is_undeliverable(cc));

    let from: Mailbox = config
        .smtp_from_email
        .parse()
        .map_err(|e| invalid("SMTP_FROM_EMAIL", &e))?;
    let to: Mailbox = to_email.parse().map_err(|e| invalid("recipient", &e))?;

    let mut builder = Message::builder().from(from).to(to).subject(subject);
    if let Some(cc) = cc_email {
        let cc: Mailbox = cc.parse().map_err(|e| invalid("cc recipient", &e))?;
        builder = builder.cc(cc);
    }

    let message = builder
        .multipart(MultiPart::alternative_plain_html(text, html))
        .map_err(|e| invalid("message", &e))?;

    build_transport(config)?.send(message).await.map_err(|e| {
        tracing::error!("SMTP send error: {e}");
        AppError::InternalServerError("Sähköpostin lähetys epäonnistui.".to_string())
    })?;

    Ok(())
}

pub async fn send_otp_email(
    config: &Config,
    to_email: &str,
    otp_code: &str,
) -> Result<(), AppError> {
    let text = format!(
        "Kirjautumiskoodisi: {otp_code}\n\nKoodi on voimassa 10 minuuttia. Jos et pyytänyt tätä koodia, voit jättää tämän viestin huomiotta."
    );
    send_email(
        config,
        to_email,
        None,
        "Kirjautumiskoodisi - Varauskalenteri",
        otp_html(otp_code),
        text,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::is_undeliverable;

    #[test]
    fn invalid_domain_is_undeliverable() {
        assert!(is_undeliverable("anonymized-1234@anonymized.invalid"));
        assert!(is_undeliverable("x@invalid"));
        assert!(is_undeliverable("x@Example.INVALID"));
        assert!(is_undeliverable("Removed <x@invalid>"));
        assert!(!is_undeliverable("aino@example.test"));
        assert!(!is_undeliverable("invalid@example.test"));
    }
}
