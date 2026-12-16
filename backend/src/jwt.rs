use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use chrono::Utc;
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    config::Config,
    error::{AppError, AppResult},
    state::AppState,
};

#[derive(Serialize, Deserialize)]
struct Claims {
    sub: Uuid,
    email: String,
    role: String,
    exp: i64,
}

pub fn issue_token(config: &Config, id: Uuid, email: &str, role: &str) -> AppResult<String> {
    let claims = Claims {
        sub: id,
        email: email.to_string(),
        role: role.to_string(),
        exp: Utc::now().timestamp() + config.jwt_ttl_seconds,
    };
    let key = EncodingKey::from_secret(config.jwt_secret.as_bytes())
        .map_err(|e| AppError::Internal(e.into()))?;
    encode(&Header::default(), &claims, &key).map_err(|e| AppError::Internal(e.into()))
}

/// The authenticated caller. Add it as a handler argument to require a valid JWT.
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: Uuid,
    pub email: String,
    pub role: String,
}

impl AuthUser {
    pub fn require_admin(&self) -> AppResult<()> {
        if self.role == "admin" {
            Ok(())
        } else {
            Err(AppError::Forbidden("only an admin can do this".into()))
        }
    }
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> AppResult<Self> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or_else(|| AppError::Unauthorized("missing bearer token".into()))?;
        let key = DecodingKey::from_secret(state.config.jwt_secret.as_bytes())
            .map_err(|e| AppError::Internal(e.into()))?;
        let claims = decode::<Claims>(token, &key, &Validation::default())
            .map_err(|_| AppError::Unauthorized("invalid or expired token".into()))?
            .claims;
        Ok(Self {
            id: claims.sub,
            email: claims.email,
            role: claims.role,
        })
    }
}
