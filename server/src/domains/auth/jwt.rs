use chrono::{Duration, Utc};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{domains::users::models::Role, errors::AppError};

/// Claims embedded inside every issued Access JWT
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claims {
    pub sub: Uuid, // User ID
    /// Legacy: the user's single group, in tokens issued before users could have several.
    /// Never read; groups are looked up from `user_groups` when needed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<Uuid>,
    pub role: Role,
    pub exp: usize, // Expiration Unix Timestamp
    pub iat: usize, // Issued At Unix Timestamp
    /// Session (refresh token chain) this token was issued for. Absent in tokens issued
    /// before session management existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sid: Option<Uuid>,
    /// Admin acting as this user (impersonation). Absent in normal sessions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub act: Option<Uuid>,
}

/// Encodes a JWT token with user_id, role, and an expiration TTL in seconds.
pub fn encode_jwt(
    user_id: Uuid,
    role: Role,
    secret: &str,
    expiration_seconds: u64,
) -> Result<String, AppError> {
    encode_jwt_for_session(
        user_id,
        role,
        None,
        None,
        secret,
        expiration_seconds,
    )
}

/// Like `encode_jwt`, but ties the token to a session so clients can tell which one is current,
/// and records the admin behind an impersonation session.
pub fn encode_jwt_for_session(
    user_id: Uuid,
    role: Role,
    session_id: Option<Uuid>,
    impersonator_id: Option<Uuid>,
    secret: &str,
    expiration_seconds: u64,
) -> Result<String, AppError> {
    let now = Utc::now();
    let expire = now + Duration::seconds(expiration_seconds as i64);

    let claims = Claims {
        sub: user_id,
        group_id: None,
        role,
        exp: expire.timestamp() as usize,
        iat: now.timestamp() as usize,
        sid: session_id,
        act: impersonator_id,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::InternalServerError(format!("JWT encoding error: {e}")))
}

/// Decodes and validates a JWT token signature and expiration against the secret key.
pub fn decode_jwt(token: &str, secret: &str) -> Result<Claims, AppError> {
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map(|data| data.claims)
    .map_err(|_| AppError::Unauthorized("Invalid or expired access token".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domains::users::models::Role;

    const TEST_SECRET: &str = "super-secret-key-for-testing-jwt-12345";

    #[test]
    fn test_encode_and_decode_jwt_success() {
        let user_id = Uuid::new_v4();
        let role = Role::Admin;

        let token = encode_jwt(user_id, role, TEST_SECRET, 900)
            .expect("Encoding JWT should succeed");

        let claims = decode_jwt(&token, TEST_SECRET).expect("Decoding JWT should succeed");

        assert_eq!(claims.sub, user_id);
        assert_eq!(claims.group_id, None);
        assert_eq!(claims.role, Role::Admin);
    }

    #[test]
    fn test_jwt_session_claim_roundtrip_and_legacy_tokens() {
        let sid = Uuid::new_v4();
        let token = encode_jwt_for_session(
            Uuid::new_v4(),
            Role::User,
            Some(sid),
            None,
            TEST_SECRET,
            900,
        )
        .unwrap();
        assert_eq!(decode_jwt(&token, TEST_SECRET).unwrap().sid, Some(sid));

        // A token without a session claim still decodes
        let legacy =
            encode_jwt(Uuid::new_v4(), Role::User, TEST_SECRET, 900).unwrap();
        let claims = decode_jwt(&legacy, TEST_SECRET).unwrap();
        assert_eq!(claims.sid, None);
        assert_eq!(claims.act, None);
    }

    #[test]
    fn test_jwt_impersonator_claim_roundtrip() {
        let admin = Uuid::new_v4();
        let token = encode_jwt_for_session(
            Uuid::new_v4(),
            Role::User,
            Some(Uuid::new_v4()),
            Some(admin),
            TEST_SECRET,
            900,
        )
        .unwrap();
        assert_eq!(decode_jwt(&token, TEST_SECRET).unwrap().act, Some(admin));
    }

    #[test]
    fn test_decode_jwt_wrong_secret() {
        let user_id = Uuid::new_v4();

        let token = encode_jwt(user_id, Role::User, TEST_SECRET, 900)
            .expect("Encoding JWT should succeed");

        let result = decode_jwt(&token, "wrong-secret-key-12345");
        assert!(matches!(result, Err(AppError::Unauthorized(_))));
    }

    #[test]
    fn test_decode_jwt_malformed_token() {
        let result = decode_jwt("not.a.valid.jwt.string", TEST_SECRET);
        assert!(matches!(result, Err(AppError::Unauthorized(_))));
    }

    #[test]
    fn test_decode_jwt_expired() {
        let user_id = Uuid::new_v4();
        let group_id = Uuid::new_v4();

        // jsonwebtoken's Validation::default() allows a 60-second clock skew (leeway).
        // To reliably test expiration, we set `exp` to 120 seconds in the past.
        let now = Utc::now();
        let expired_time = now - Duration::seconds(120);

        let expired_claims = Claims {
            sub: user_id,
            // Tokens from before user_groups still carry the legacy field
            group_id: Some(group_id),
            role: Role::User,
            exp: expired_time.timestamp() as usize,
            iat: (now - Duration::seconds(300)).timestamp() as usize,
            sid: None,
            act: None,
        };

        let token = encode(
            &Header::default(),
            &expired_claims,
            &EncodingKey::from_secret(TEST_SECRET.as_bytes()),
        )
        .unwrap();

        let result = decode_jwt(&token, TEST_SECRET);
        assert!(matches!(result, Err(AppError::Unauthorized(_))));
    }
}
