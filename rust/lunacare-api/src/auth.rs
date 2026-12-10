use crate::db::PgStore;
use chrono::{Duration, Utc};
use http::HeaderMap;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const JWT_ISSUER: &str = "lunacare-backend";
pub const JWT_AUDIENCE: &str = "lunacare-client";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Claims {
    pub sub: String,
    pub email: String,
    pub role: String,
    pub is_premium: bool,
    pub iss: String,
    pub aud: String,
    pub iat: usize,
    pub exp: usize,
}

#[derive(Debug, Clone)]
pub struct AuthenticatedUser {
    pub id: Uuid,
    pub email: String,
    pub role: String,
    pub is_premium: bool,
}

pub enum AuthFailure {
    MissingBearer,
    InvalidToken,
}

pub fn sign_user_token(
    jwt_secret: &str,
    user_id: Uuid,
    email: &str,
    role: &str,
    is_premium: bool,
) -> Result<String, jsonwebtoken::errors::Error> {
    let now = Utc::now();
    let exp = now + Duration::hours(1);
    let claims = Claims {
        sub: user_id.to_string(),
        email: email.to_string(),
        role: role.to_string(),
        is_premium,
        iss: JWT_ISSUER.to_string(),
        aud: JWT_AUDIENCE.to_string(),
        iat: now.timestamp().max(0) as usize,
        exp: exp.timestamp().max(0) as usize,
    };
    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(jwt_secret.as_bytes()),
    )
}

/// Verifies HS256 JWT signature, issuer, audience, and expiry, then loads the live
/// server-side `UserRecord` so deleted accounts and forged role/premium claims fail closed.
pub async fn authenticate_request(
    headers: &HeaderMap,
    jwt_secret: &str,
    store: &PgStore,
) -> Result<AuthenticatedUser, AuthFailure> {
    let Some(raw_auth) = headers.get(http::header::AUTHORIZATION) else {
        return Err(AuthFailure::MissingBearer);
    };
    let Ok(auth_str) = raw_auth.to_str() else {
        return Err(AuthFailure::InvalidToken);
    };
    let Some(token_part) = auth_str.strip_prefix("Bearer ") else {
        return Err(AuthFailure::MissingBearer);
    };
    let token = token_part.trim();
    if token.is_empty() {
        return Err(AuthFailure::InvalidToken);
    }

    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[JWT_ISSUER]);
    validation.set_audience(&[JWT_AUDIENCE]);

    let token_data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(jwt_secret.as_bytes()),
        &validation,
    )
    .map_err(|_| AuthFailure::InvalidToken)?;

    let user_id = Uuid::parse_str(&token_data.claims.sub).map_err(|_| AuthFailure::InvalidToken)?;
    let live_user = store
        .get_user_by_id(user_id)
        .await
        .map_err(|_| AuthFailure::InvalidToken)?
        .ok_or(AuthFailure::InvalidToken)?;

    Ok(AuthenticatedUser {
        id: live_user.id,
        email: live_user.email,
        role: live_user.role,
        is_premium: live_user.is_premium,
    })
}

pub async fn optional_authenticate(
    headers: &HeaderMap,
    jwt_secret: &str,
    store: &PgStore,
) -> Option<AuthenticatedUser> {
    authenticate_request(headers, jwt_secret, store).await.ok()
}
