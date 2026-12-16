use axum::{
    body::{Body, HttpBody, to_bytes},
    extract::{ConnectInfo, MatchedPath, RawPathParams, Request, State},
    http::{Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde_json::Value;

use super::{db, models::NewAuditEvent};
use crate::{
    domains::auth::{AuthState, jwt},
    utils::client_ip::client_ip,
};

/// GET routes that return personal data; reading them is recorded when signed in
pub const PERSONAL_DATA_READS: &[&str] = &[
    "/audit",
    "/feedback/bug-reports",
    "/feedback/bug-reports/{id}",
    "/feedback/reservations",
    "/feedback/reservations/{id}",
    "/feedback/surveys",
    "/people",
    "/people/{id}",
    "/people/{id}/reservations",
    "/privacy/search",
    "/privacy/users/{id}",
    "/users",
    "/users/{id}",
    "/users/{id}/sessions",
];

/// Routine requests that change nothing worth recording and would drown out the rest
const NOT_RECORDED: &[&str] = &[
    "/auth/refresh",
    "/email-templates/{key}/preview",
    "/news/read-all",
    "/news/{id}/read",
    "/reservations/check-conflicts",
];

/// Sign-ins: the account comes from the `email` sent
const SIGN_INS: &[&str] = &["/auth/login", "/auth/otp/verify"];

/// Requests over this size are refused anyway (axum's default body limit)
const MAX_BODY: usize = 2 * 1024 * 1024;
/// Created records' ids are looked for in responses up to this size
const MAX_RESPONSE_PEEK: usize = 1024 * 1024;
const MAX_USER_AGENT: usize = 255;

fn is_write(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}

/// Top-level keys of a JSON object body, sorted; never the values
pub fn field_names(body: &[u8]) -> Vec<String> {
    match serde_json::from_slice::<Value>(body) {
        Ok(Value::Object(map)) => {
            let mut keys: Vec<String> = map.keys().cloned().collect();
            keys.sort();
            keys
        }
        _ => vec![],
    }
}

/// The route's first segment, e.g. `reservations` for `/reservations/{id}/cancel`; routes whose
/// parameter is a user elsewhere say `users`
pub fn target_type(route: &str) -> Option<String> {
    if route == "/auth/impersonate/{user_id}" || route.starts_with("/privacy/users/{id}") {
        return Some("users".to_string());
    }
    route
        .trim_start_matches('/')
        .split('/')
        .next()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn json_string(body: &[u8], key: &str) -> Option<String> {
    match serde_json::from_slice::<Value>(body) {
        Ok(Value::Object(map)) => match map.get(key) {
            Some(Value::String(s)) => Some(s.clone()),
            Some(Value::Number(n)) => Some(n.to_string()),
            _ => None,
        },
        _ => None,
    }
}

fn is_json(headers: &axum::http::HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/json"))
}

/// Records the request in the audit log; see the module docs for what and when
pub async fn record(State(state): State<AuthState>, req: Request, next: Next) -> Response {
    let Some(route) = req
        .extensions()
        .get::<MatchedPath>()
        .map(|m| m.as_str().to_string())
    else {
        return next.run(req).await;
    };
    let method = req.method().clone();
    let write = is_write(&method);
    if NOT_RECORDED.contains(&route.as_str()) {
        return next.run(req).await;
    }

    // Who: from the bearer token, if it is valid
    let claims = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .and_then(|token| jwt::decode_jwt(token, &state.config.jwt_secret).ok());
    let personal_read = method == Method::GET && PERSONAL_DATA_READS.contains(&route.as_str());
    if !write && !(personal_read && claims.is_some()) {
        return next.run(req).await;
    }

    let (mut parts, body) = req.into_parts();
    let first_param = {
        use axum::extract::FromRequestParts;
        RawPathParams::from_request_parts(&mut parts, &state)
            .await
            .ok()
            .and_then(|params| params.iter().next().map(|(_, v)| v.to_string()))
    };
    let peer = parts
        .extensions
        .get::<ConnectInfo<std::net::SocketAddr>>()
        .map(|c| c.0);
    let ip = client_ip(&parts.headers, peer, state.config.trusted_proxy_hops);
    let user_agent = parts
        .headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|ua| ua.chars().take(MAX_USER_AGENT).collect());

    // Field names (and a sign-in's email) from the body, which is passed on unchanged
    let (body, fields, sign_in_email) = if write {
        let Ok(bytes) = to_bytes(body, MAX_BODY).await else {
            return StatusCode::PAYLOAD_TOO_LARGE.into_response();
        };
        let fields = field_names(&bytes);
        let email = SIGN_INS
            .contains(&route.as_str())
            .then(|| json_string(&bytes, "email"))
            .flatten();
        (Body::from(bytes), fields, email)
    } else {
        (body, vec![], None)
    };

    let response = next.run(Request::from_parts(parts, body)).await;
    let status = response.status();

    // A created record's id, when the path has none
    let (response, created_id) = if first_param.is_none()
        && method == Method::POST
        && status.is_success()
        && is_json(response.headers())
    {
        let (parts, body) = response.into_parts();
        // Only bodies of a known, small size: reading one can then not fail half-way
        let small = body
            .size_hint()
            .exact()
            .is_some_and(|n| n <= MAX_RESPONSE_PEEK as u64);
        if !small {
            (Response::from_parts(parts, body), None)
        } else if let Ok(bytes) = to_bytes(body, MAX_RESPONSE_PEEK).await {
            let id = json_string(&bytes, "id");
            (Response::from_parts(parts, Body::from(bytes)), id)
        } else {
            // Unreachable in practice: the size was known and within the limit
            (StatusCode::INTERNAL_SERVER_ERROR.into_response(), None)
        }
    } else {
        (response, None)
    };

    let mut event = NewAuditEvent {
        actor_id: claims.as_ref().map(|c| c.sub),
        impersonator_id: claims.as_ref().and_then(|c| c.act),
        session_id: claims.as_ref().and_then(|c| c.sid),
        method: method.to_string(),
        route: route.clone(),
        target_type: target_type(&route),
        target_id: first_param.or(created_id),
        status: status.as_u16(),
        ip,
        user_agent,
        fields,
    };
    if let Some(email) = sign_in_email {
        match db::user_id_by_email(&state.pool, &email).await {
            // Signed in as the account, or tried to
            Ok(Some(id)) if status.is_success() => event.actor_id = Some(id),
            Ok(Some(id)) => {
                event.target_type = Some("users".to_string());
                event.target_id = Some(id.to_string());
            }
            Ok(None) => {}
            Err(err) => tracing::error!("Audit: sign-in account lookup failed: {err}"),
        }
    }
    if let Err(err) = db::insert(&state.pool, &event).await {
        tracing::error!(route = %event.route, "Audit event not recorded: {err}");
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_names_are_sorted_keys_only() {
        let body = br#"{"password":"hunter2","email":"a@example.test","nested":{"x":1}}"#;
        assert_eq!(field_names(body), ["email", "nested", "password"]);
        assert!(field_names(b"[1,2]").is_empty());
        assert!(field_names(b"not json").is_empty());
        assert!(field_names(b"").is_empty());
    }

    #[test]
    fn target_type_is_the_first_segment() {
        assert_eq!(
            target_type("/reservations/{id}/cancel").as_deref(),
            Some("reservations")
        );
        assert_eq!(target_type("/users").as_deref(), Some("users"));
        assert_eq!(target_type("/privacy/users/{id}").as_deref(), Some("users"));
        assert_eq!(target_type("/privacy/search").as_deref(), Some("privacy"));
        assert_eq!(
            target_type("/auth/impersonate/{user_id}").as_deref(),
            Some("users")
        );
        assert_eq!(target_type("/"), None);
    }

    #[test]
    fn json_string_reads_ids() {
        assert_eq!(
            json_string(br#"{"id":"abc"}"#, "id").as_deref(),
            Some("abc")
        );
        assert_eq!(json_string(br#"{"id":42}"#, "id").as_deref(), Some("42"));
        assert_eq!(json_string(br#"{"other":1}"#, "id"), None);
    }
}
