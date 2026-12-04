use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::utils::{redact::Redacted, trim::deserialize_trimmed_string};
use std::fmt;

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct RefreshToken {
    pub id: Uuid,
    pub user_id: Uuid,
    pub token_hash: String,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
}

#[derive(Serialize, ToSchema)]
pub struct AuthTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String, // Always "Bearer"
    pub expires_in: u64,    // Access token lifetime in seconds
}

/// An active login session (one per device/browser)
#[derive(Debug, Serialize, ToSchema)]
pub struct SessionInfo {
    pub session_id: Uuid,
    pub started_at: DateTime<Utc>,
    pub last_active_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub user_agent: Option<String>,
    pub ip: Option<String>,
    /// True for the session making this request (only known for the user's own list)
    pub current: bool,
    /// Admin acting as the user in this session (impersonation)
    pub impersonated_by: Option<Uuid>,
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct RegisterPayload {
    /// Groups the new user joins; none is fine
    #[serde(default)]
    pub group_ids: Vec<Uuid>,

    #[serde(deserialize_with = "deserialize_trimmed_string")]
    #[validate(length(min = 1, message = "Name is required"))]
    pub name: String,

    #[serde(deserialize_with = "deserialize_trimmed_string")]
    #[validate(email(message = "Invalid email address format"))]
    pub email: String,

    #[validate(length(min = 8, message = "Password must be at least 8 characters"))]
    pub password: String,
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct LoginPayload {
    #[serde(deserialize_with = "deserialize_trimmed_string")]
    #[validate(email(message = "Invalid email address format"))]
    pub email: String,

    #[validate(length(min = 1, message = "Password cannot be empty"))]
    pub password: String,
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct RefreshPayload {
    pub refresh_token: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct RequestOtpPayload {
    #[serde(deserialize_with = "deserialize_trimmed_string")]
    #[validate(email(message = "Invalid email address format"))]
    pub email: String,
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct VerifyOtpPayload {
    #[serde(deserialize_with = "deserialize_trimmed_string")]
    #[validate(email(message = "Invalid email address format"))]
    pub email: String,

    #[serde(deserialize_with = "deserialize_trimmed_string")]
    #[validate(length(min = 6, max = 6, message = "OTP code must be 6 digits"))]
    pub code: String,
}

// Hand-written so passwords, tokens and OTP codes never reach the logs

impl fmt::Debug for AuthTokens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuthTokens")
            .field("access_token", &Redacted)
            .field("refresh_token", &Redacted)
            .field("token_type", &self.token_type)
            .field("expires_in", &self.expires_in)
            .finish()
    }
}

impl fmt::Debug for RegisterPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RegisterPayload")
            .field("group_ids", &self.group_ids)
            .field("name", &self.name)
            .field("email", &self.email)
            .field("password", &Redacted)
            .finish()
    }
}

impl fmt::Debug for LoginPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoginPayload")
            .field("email", &self.email)
            .field("password", &Redacted)
            .finish()
    }
}

impl fmt::Debug for RefreshPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RefreshPayload")
            .field("refresh_token", &Redacted)
            .finish()
    }
}

impl fmt::Debug for VerifyOtpPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VerifyOtpPayload")
            .field("email", &self.email)
            .field("code", &Redacted)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;
    use validator::Validate;

    // --- RegisterPayload Tests ---

    #[test]
    fn test_register_payload_valid() {
        let payload = RegisterPayload {
            group_ids: vec![Uuid::new_v4()],
            name: "Test User".to_string(),
            email: "user@example.com".to_string(),
            password: "securepassword123".to_string(),
        };

        assert!(payload.validate().is_ok());
    }

    #[test]
    fn test_register_payload_invalid_email() {
        let payload = RegisterPayload {
            group_ids: vec![Uuid::new_v4()],
            name: "Test User".to_string(),
            email: "not-an-email".to_string(),
            password: "securepassword123".to_string(),
        };

        let result = payload.validate();
        assert!(result.is_err());

        let errors = result.unwrap_err().to_string();
        assert!(errors.contains("Invalid email address format"));
    }

    #[test]
    fn test_register_payload_short_password() {
        let payload = RegisterPayload {
            group_ids: vec![Uuid::new_v4()],
            name: "Test User".to_string(),
            email: "user@example.com".to_string(),
            password: "short".to_string(), // < 8 characters
        };

        let result = payload.validate();
        assert!(result.is_err());

        let errors = result.unwrap_err().to_string();
        assert!(errors.contains("Password must be at least 8 characters"));
    }

    #[test]
    fn test_request_otp_payload_validation() {
        let valid = RequestOtpPayload {
            email: "valid@example.com".to_string(),
        };
        assert!(valid.validate().is_ok());

        let invalid = RequestOtpPayload {
            email: "not-an-email".to_string(),
        };
        assert!(invalid.validate().is_err());
    }

    #[test]
    fn test_verify_otp_payload_validation() {
        let valid = VerifyOtpPayload {
            email: "valid@example.com".to_string(),
            code: "123456".to_string(),
        };
        assert!(valid.validate().is_ok());

        let short_code = VerifyOtpPayload {
            email: "valid@example.com".to_string(),
            code: "123".to_string(),
        };
        assert!(short_code.validate().is_err());
    }

    // --- LoginPayload Tests ---

    #[test]
    fn test_login_payload_valid() {
        let payload = LoginPayload {
            email: "user@example.com".to_string(),
            password: "password123".to_string(),
        };

        assert!(payload.validate().is_ok());
    }

    #[test]
    fn test_login_payload_invalid_email() {
        let payload = LoginPayload {
            email: "bademail".to_string(),
            password: "password123".to_string(),
        };

        let result = payload.validate();
        assert!(result.is_err());

        let errors = result.unwrap_err().to_string();
        assert!(errors.contains("Invalid email address format"));
    }

    #[test]
    fn test_login_payload_empty_password() {
        let payload = LoginPayload {
            email: "user@example.com".to_string(),
            password: "".to_string(),
        };

        let result = payload.validate();
        assert!(result.is_err());

        let errors = result.unwrap_err().to_string();
        assert!(errors.contains("Password cannot be empty"));
    }

    // --- RefreshPayload Tests ---

    #[test]
    fn test_refresh_payload_valid() {
        let payload = RefreshPayload {
            refresh_token: "valid-token-string".to_string(),
        };

        assert!(payload.validate().is_ok());
    }

    // --- Debug output never shows secrets ---

    #[test]
    fn test_debug_redacts_secrets() {
        let login = LoginPayload {
            email: "user@example.test".into(),
            password: "hunter2-secret".into(),
        };
        let refresh = RefreshPayload {
            refresh_token: "refresh-secret".into(),
        };
        let otp = VerifyOtpPayload {
            email: "user@example.test".into(),
            code: "123456".into(),
        };
        let register = RegisterPayload {
            group_ids: vec![],
            name: "Test".into(),
            email: "user@example.test".into(),
            password: "hunter2-secret".into(),
        };
        let tokens = AuthTokens {
            access_token: "access-secret".into(),
            refresh_token: "refresh-secret".into(),
            token_type: "Bearer".into(),
            expires_in: 900,
        };

        let out = format!("{login:?} {refresh:?} {otp:?} {register:?} {tokens:?}");
        for secret in [
            "hunter2-secret",
            "refresh-secret",
            "123456",
            "access-secret",
        ] {
            assert!(!out.contains(secret), "{secret} leaked: {out}");
        }
        assert!(out.contains("user@example.test"));
        assert!(out.contains("<redacted>"));
    }
}
