use std::time::Duration;

use crate::config::{Config, SmtpTls};
use crate::errors::AppError;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, MultiPart},
    transport::smtp::authentication::Credentials,
};

/// The longest one SMTP session may take, from connecting to the closing QUIT. lettre's own
/// timeout only covers connecting: after the message has been accepted it waits for the reply to
/// QUIT without a limit, and when the server stalls there, the caller would wait forever although
/// the message is already on its way.
const SESSION_TIMEOUT: Duration = Duration::from_secs(30);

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
    .port(config.smtp_port)
    .timeout(Some(SESSION_TIMEOUT));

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

/// Sends one message with HTML and plain-text alternatives and returns the mail server's
/// reply to it, or `None` when nothing was sent. Undeliverable recipients
/// ([`is_undeliverable`]) are skipped, and an undeliverable cc is dropped. Use
/// [`crate::domains::email_log::send`], which also records what was sent.
pub async fn send_email(
    config: &Config,
    to_email: &str,
    cc_email: Option<&str>,
    subject: &str,
    html: String,
    text: String,
) -> Result<Option<String>, AppError> {
    let invalid = |what: &str, e: &dyn std::fmt::Display| {
        tracing::error!("Invalid {what} for email: {e}");
        AppError::InternalServerError("Sähköpostin lähetys epäonnistui.".to_string())
    };

    if is_undeliverable(to_email) {
        tracing::info!("Not sending \"{subject}\" to an undeliverable address");
        return Ok(None);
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

    deliver(&build_transport(config)?, message, SESSION_TIMEOUT)
        .await
        .map(Some)
}

/// Sends `message`, giving up after `limit`, and returns the server's reply
async fn deliver(
    transport: &AsyncSmtpTransport<Tokio1Executor>,
    message: Message,
    limit: Duration,
) -> Result<String, AppError> {
    let failed = || AppError::InternalServerError("Sähköpostin lähetys epäonnistui.".to_string());
    match tokio::time::timeout(limit, transport.send(message)).await {
        Ok(Ok(response)) => Ok(response.message().collect::<Vec<_>>().join(" ")),
        Ok(Err(e)) => {
            tracing::error!("SMTP send error: {e}");
            Err(failed())
        }
        Err(_) => {
            // Most often the server stalled after accepting the message, so it may still arrive
            tracing::error!(
                "SMTP session did not finish in {} s; the message may have been sent",
                limit.as_secs()
            );
            Err(failed())
        }
    }
}

/// The sign-in code email: subject, HTML and plain text
pub fn otp_message(otp_code: &str) -> (&'static str, String, String) {
    let text = format!(
        "Kirjautumiskoodisi: {otp_code}\n\nKoodi on voimassa 10 minuuttia. Jos et pyytänyt tätä koodia, voit jättää tämän viestin huomiotta."
    );
    (
        "Kirjautumiskoodisi - Varauskalenteri",
        otp_html(otp_code),
        text,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
        net::TcpListener,
    };

    /// A plain SMTP server that accepts the message and then never answers QUIT, as the
    /// production server sometimes does
    async fn stalling_server() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let (read, mut write) = socket.into_split();
            let mut lines = BufReader::new(read).lines();
            write.write_all(b"220 test ESMTP\r\n").await.unwrap();
            let mut in_data = false;
            while let Ok(Some(line)) = lines.next_line().await {
                let reply: &[u8] = if in_data {
                    if line != "." {
                        continue;
                    }
                    in_data = false;
                    b"250 queued\r\n"
                } else if line.starts_with("EHLO") {
                    b"250 test\r\n"
                } else if line == "DATA" {
                    in_data = true;
                    b"354 go ahead\r\n"
                } else if line == "QUIT" {
                    // Stall: keep the connection open without a reply
                    std::future::pending::<()>().await;
                    unreachable!()
                } else {
                    b"250 ok\r\n"
                };
                write.write_all(reply).await.unwrap();
            }
        });
        port
    }

    #[tokio::test]
    async fn a_stalled_session_is_given_up() {
        let port = stalling_server().await;
        let transport = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous("127.0.0.1")
            .port(port)
            .build();
        let message = Message::builder()
            .from("Kuutar <noreply@example.test>".parse().unwrap())
            .to("someone@example.test".parse().unwrap())
            .subject("Test")
            .body("Hello".to_string())
            .unwrap();

        let started = std::time::Instant::now();
        let result = deliver(&transport, message, Duration::from_millis(500)).await;
        assert!(result.is_err());
        assert!(started.elapsed() < Duration::from_secs(5));
    }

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
