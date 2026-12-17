mod common;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use chrono::{Duration, Utc};
use common::{setup_admin_token, setup_user_token, test_config};
use kuutar::{
    app,
    config::{Config, SmtpTls},
    domains::{email_log, users::models::Role},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};
use tower::ServiceExt;
use uuid::Uuid;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header as header_is, method, path, query_param},
};

const TEM_ID: &str = "3f2a9c1e-0b7d-4a5e-9c3f-1d2e3f4a5b6c";

async fn request(app: &Router, method: &str, uri: &str, auth: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, auth)
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// A plain SMTP server that accepts one message and names it in its reply, as TEM may
async fn smtp_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let (read, mut write) = socket.into_split();
        let mut lines = BufReader::new(read).lines();
        write.write_all(b"220 test ESMTP\r\n").await.unwrap();
        let mut in_data = false;
        while let Ok(Some(line)) = lines.next_line().await {
            let reply = if in_data {
                if line != "." {
                    continue;
                }
                in_data = false;
                format!("250 2.0.0 Ok: queued as {TEM_ID}\r\n")
            } else if line.starts_with("EHLO") {
                "250 test\r\n".to_string()
            } else if line == "DATA" {
                in_data = true;
                "354 go ahead\r\n".to_string()
            } else if line == "QUIT" {
                "221 bye\r\n".to_string()
            } else {
                "250 ok\r\n".to_string()
            };
            write.write_all(reply.as_bytes()).await.unwrap();
        }
    });
    port
}

async fn insert_row(
    pool: &PgPool,
    recipient: &str,
    sent_minutes_ago: i64,
    tem_message_id: Option<&str>,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO email_log (kind, recipient, role, subject, sent_at, tem_message_id) \
         VALUES ('reservation_confirmed', $1, 'to', 'Varaus vahvistettu', $2, $3) RETURNING id",
    )
    .bind(recipient)
    .bind(Utc::now() - Duration::minutes(sent_minutes_ago))
    .bind(tem_message_id)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn json_request(
    app: &Router,
    method: &str,
    uri: &str,
    auth: &str,
    body: Value,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, auth)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn block(pool: &PgPool, email: &str) {
    sqlx::query("INSERT INTO email_blocks (email, reason, details) VALUES ($1, 'mailbox_not_found', '553 No such user')")
        .bind(email)
        .execute(pool)
        .await
        .unwrap();
}

fn smtp_config(port: u16) -> Config {
    Config {
        smtp_host: Some("127.0.0.1".to_string()),
        smtp_port: port,
        smtp_tls: SmtpTls::None,
        ..test_config()
    }
}

async fn status_of(pool: &PgPool, id: Uuid) -> (String, Option<String>, bool) {
    sqlx::query_as::<_, (String, Option<String>, bool)>(
        "SELECT status, details, delivered_at IS NOT NULL FROM email_log WHERE id = $1",
    )
    .bind(id)
    .fetch_one(pool)
    .await
    .unwrap()
}

fn tem_config(server: &MockServer) -> Config {
    Config {
        tem_secret_key: Some("tem-secret".to_string()),
        tem_project_id: Some("project".to_string()),
        tem_api_url: server.uri(),
        ..test_config()
    }
}

#[sqlx::test]
async fn sending_records_every_recipient(pool: PgPool) {
    let port = smtp_server().await;
    let config = Config {
        smtp_host: Some("127.0.0.1".to_string()),
        smtp_port: port,
        smtp_tls: SmtpTls::None,
        ..test_config()
    };
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    let meta = email_log::Outgoing {
        kind: "reservation_created",
        user_id: Some(user_id),
        reservation_id: None,
    };
    email_log::send(
        &pool,
        &config,
        meta,
        "Aino@Example.test",
        Some("contact@example.test"),
        "Varaus vastaanotettu",
        "<p>Hei</p>".to_string(),
        "Hei".to_string(),
    )
    .await
    .unwrap();

    let rows = sqlx::query_as::<_, (String, String, String, Option<String>, Option<Uuid>)>(
        "SELECT recipient, role, status, tem_message_id, user_id FROM email_log ORDER BY role DESC",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        rows,
        [
            (
                "aino@example.test".to_string(),
                "to".to_string(),
                "accepted".to_string(),
                Some(TEM_ID.to_string()),
                Some(user_id)
            ),
            (
                "contact@example.test".to_string(),
                "cc".to_string(),
                "accepted".to_string(),
                Some(TEM_ID.to_string()),
                Some(user_id)
            ),
        ]
    );
}

#[sqlx::test]
async fn a_failed_send_is_recorded_as_failed(pool: PgPool) {
    // Nothing listens on this port
    let port = TcpListener::bind("127.0.0.1:0")
        .await
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let config = Config {
        smtp_host: Some("127.0.0.1".to_string()),
        smtp_port: port,
        smtp_tls: SmtpTls::None,
        ..test_config()
    };
    let meta = email_log::Outgoing {
        kind: "user_welcome",
        user_id: None,
        reservation_id: None,
    };
    let result = email_log::send(
        &pool,
        &config,
        meta,
        "aino@example.test",
        None,
        "Tervetuloa",
        String::new(),
        String::new(),
    )
    .await;
    assert!(result.is_err());
    let status: String = sqlx::query_scalar("SELECT status FROM email_log")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(status, "failed");
}

#[sqlx::test]
async fn sync_reads_outcomes_from_the_mail_service(pool: PgPool) {
    let server = MockServer::start().await;
    let emails_path = "/transactional-email/v1alpha1/regions/fr-par/emails";
    let now = Utc::now();

    // Found by message id: delivered
    let by_id = insert_row(&pool, "aino@example.test", 30, Some(TEM_ID)).await;
    Mock::given(method("GET"))
        .and(path(emails_path))
        .and(header_is("X-Auth-Token", "tem-secret"))
        .and(query_param("project_id", "project"))
        .and(query_param("message_id", TEM_ID))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "total_count": 1,
            "emails": [{
                "mail_rcpt": "aino@example.test",
                "subject": "Varaus vahvistettu",
                "status": "sent",
                "created_at": (now - Duration::minutes(30)).to_rfc3339(),
                "updated_at": (now - Duration::minutes(29)).to_rfc3339(),
                "last_tries": [{
                    "tried_at": (now - Duration::minutes(29)).to_rfc3339(),
                    "code": 250,
                    "message": "2.0.0 OK"
                }]
            }]
        })))
        .mount(&server)
        .await;

    // Found by recipient: the mailbox does not exist
    let by_recipient = insert_row(&pool, "nobody@example.test", 60, None).await;
    Mock::given(method("GET"))
        .and(path(emails_path))
        .and(query_param("mail_rcpt", "nobody@example.test"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "total_count": 2,
            "emails": [
                {
                    // Another email to the same address, further away in time
                    "mail_rcpt": "nobody@example.test",
                    "subject": "Varaus vahvistettu",
                    "status": "sent",
                    "created_at": (now - Duration::minutes(64)).to_rfc3339(),
                    "last_tries": []
                },
                {
                    "mail_rcpt": "nobody@example.test",
                    "subject": "Varaus vahvistettu",
                    "status": "failed",
                    "created_at": (now - Duration::minutes(60)).to_rfc3339(),
                    "last_tries": [{"code": 553, "message": "5.3.0 No such user"}]
                }
            ]
        })))
        .mount(&server)
        .await;

    // Too old to ask about: given up on
    let old = insert_row(&pool, "old@example.test", 15 * 24 * 60, None).await;

    let report = email_log::tem::sync(&pool, &tem_config(&server), now)
        .await
        .unwrap();
    assert_eq!(
        (
            report.delivered,
            report.failed,
            report.unknown,
            report.blocked
        ),
        (1, 1, 1, 1)
    );
    // "No such user" means the address does not exist: it is no longer emailed
    let blocked: Vec<String> = sqlx::query_scalar("SELECT email FROM email_blocks")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(blocked, ["nobody@example.test"]);

    assert_eq!(
        status_of(&pool, by_id).await,
        (
            "delivered".to_string(),
            Some("250 2.0.0 OK".to_string()),
            true
        )
    );
    assert_eq!(
        status_of(&pool, by_recipient).await,
        (
            "failed".to_string(),
            Some("553 5.3.0 No such user".to_string()),
            false
        )
    );
    assert_eq!(status_of(&pool, old).await.0, "unknown");
    let synced: bool = sqlx::query_scalar(
        "SELECT synced_at IS NOT NULL AND last_error IS NULL FROM email_sync_state",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(synced);
}

#[sqlx::test]
async fn the_summary_counts_outcomes_and_lists_failures(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;
    let (member, _, _) = setup_user_token(&pool, Role::User).await;

    for (recipient, status, minutes) in [
        ("a@fast.test", "delivered", 1),
        ("b@fast.test", "delivered", 3),
        ("c@slow.test", "delivered", 40),
        ("d@dead.test", "failed", 0),
        ("e@fast.test", "accepted", 0),
    ] {
        sqlx::query(
            "INSERT INTO email_log (kind, recipient, role, subject, sent_at, status, delivered_at, details) \
             VALUES ('reservation_reminder', $1, 'to', 'Muistutus', now() - interval '1 day', $2, \
                     CASE WHEN $2 = 'delivered' THEN now() - interval '1 day' + make_interval(mins => $3) END, \
                     CASE WHEN $2 = 'failed' THEN '553 No such user' END)",
        )
        .bind(recipient)
        .bind(status)
        .bind(minutes)
        .execute(&pool)
        .await
        .unwrap();
    }

    let (status, _) = request(&app, "GET", "/email/delivery", &member).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = request(&app, "POST", "/email/sync", &member).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = request(&app, "GET", "/email/delivery?days=7", &admin).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status_enabled"], false);
    let totals = &body["totals"];
    assert_eq!(
        (
            &totals["sent"],
            &totals["delivered"],
            &totals["failed"],
            &totals["pending"],
            &totals["slow"]
        ),
        (&json!(5), &json!(3), &json!(1), &json!(1), &json!(1))
    );
    assert_eq!(totals["median_seconds"], json!(180.0));
    assert_eq!(body["by_kind"][0]["kind"], "reservation_reminder");
    let domains: Vec<&str> = body["problem_domains"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["domain"].as_str().unwrap())
        .collect();
    assert_eq!(domains, ["dead.test", "slow.test"]);
    assert_eq!(body["failures"][0]["recipient"], "d@dead.test");

    // Without the TEM settings a sync is refused
    let (status, _) = request(&app, "POST", "/email/sync", &admin).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn blocked_addresses_are_left_out_except_for_sign_in_codes(pool: PgPool) {
    block(&pool, "dead@example.test").await;
    let meta = email_log::Outgoing {
        kind: "reservation_confirmed",
        user_id: None,
        reservation_id: None,
    };

    // The booker's address is blocked: the contact person still gets the email
    let config = smtp_config(smtp_server().await);
    email_log::send(
        &pool,
        &config,
        meta,
        "Dead@Example.test",
        Some("contact@example.test"),
        "Varaus vahvistettu",
        String::new(),
        String::new(),
    )
    .await
    .unwrap();
    let rows = sqlx::query_as::<_, (String, String)>("SELECT recipient, role FROM email_log")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        rows,
        [("contact@example.test".to_string(), "cc".to_string())]
    );

    // Nobody left: nothing is sent (no SMTP server is needed) and nothing is logged
    email_log::send(
        &pool,
        &test_config(),
        meta,
        "dead@example.test",
        None,
        "Varaus vahvistettu",
        String::new(),
        String::new(),
    )
    .await
    .unwrap();
    let (skipped, logged): (i32, i64) =
        sqlx::query_as("SELECT skipped, (SELECT count(*) FROM email_log) FROM email_blocks")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((skipped, logged), (2, 1));

    // A sign-in code is asked for, so it is always tried
    let config = smtp_config(smtp_server().await);
    let (_, user_id, _) = setup_user_token(&pool, Role::User).await;
    email_log::send_sign_in_code(&pool, &config, user_id, "dead@example.test", "123456")
        .await
        .unwrap();
    let codes: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM email_log WHERE kind = 'sign_in_code' AND recipient = 'dead@example.test'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(codes, 1);
}

#[sqlx::test]
async fn a_delivered_email_lifts_the_block(pool: PgPool) {
    let server = MockServer::start().await;
    let now = Utc::now();
    block(&pool, "back@example.test").await;
    insert_row(&pool, "back@example.test", 10, Some(TEM_ID)).await;
    Mock::given(method("GET"))
        .and(path("/transactional-email/v1alpha1/regions/fr-par/emails"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "emails": [{
                "mail_rcpt": "back@example.test",
                "subject": "Varaus vahvistettu",
                "status": "sent",
                "created_at": (now - Duration::minutes(10)).to_rfc3339(),
                "last_tries": []
            }]
        })))
        .mount(&server)
        .await;
    let report = email_log::tem::sync(&pool, &tem_config(&server), now)
        .await
        .unwrap();
    assert_eq!(report.unblocked, 1);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM email_blocks")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test]
async fn the_owner_is_asked_to_fix_a_blocked_address(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let (member, user_id, _) = setup_user_token(&pool, Role::User).await;
    let email: String = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(&pool)
        .await
        .unwrap();

    let (_, me) = request(&app, "GET", "/users/me", &member).await;
    assert_eq!(me["email_problem"], Value::Null);

    block(&pool, &email.to_lowercase()).await;
    let (_, me) = request(&app, "GET", "/users/me", &member).await;
    assert_eq!(me["email_problem"]["reason"], "mailbox_not_found");

    // Saving the profile confirms the address: it is tried again
    let (status, me) = json_request(
        &app,
        "PATCH",
        "/users/me",
        &member,
        json!({ "email": email }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["email_problem"], Value::Null);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM email_blocks")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test]
async fn admins_list_and_remove_blocks(pool: PgPool) {
    let app = app(pool.clone(), test_config());
    let admin = setup_admin_token(&pool).await;
    let (member, _, _) = setup_user_token(&pool, Role::User).await;
    block(&pool, "dead@example.test").await;

    let (status, _) = request(&app, "GET", "/email/blocks", &member).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, list) = request(&app, "GET", "/email/blocks", &admin).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list[0]["email"], "dead@example.test");
    assert_eq!(list[0]["contact_reservations"], 0);

    let body = json!({ "email": "Dead@Example.test" });
    let (status, _) =
        json_request(&app, "POST", "/email/blocks/remove", &member, body.clone()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) =
        json_request(&app, "POST", "/email/blocks/remove", &admin, body.clone()).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = json_request(&app, "POST", "/email/blocks/remove", &admin, body).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
