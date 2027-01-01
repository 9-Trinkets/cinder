use axum::{
    extract::{FromRequestParts, Request},
    http::{StatusCode, request::Parts},
    middleware::Next,
    response::Response,
};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::routes::AppState;
use std::sync::Arc;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: String,
    pub exp: usize,
    pub iat: usize,
}

pub fn create_token(player_id: &str, secret: &[u8]) -> Result<String, jsonwebtoken::errors::Error> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as usize;
    let claims = Claims {
        sub: player_id.to_string(),
        iat: now,
        exp: now + 86400 * 7,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret),
    )
}

pub fn validate_token(token: &str, secret: &[u8]) -> Result<Claims, jsonwebtoken::errors::Error> {
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret),
        &Validation::default(),
    )
    .map(|data| data.claims)
}

#[derive(Debug, Clone)]
pub struct AuthPlayer {
    pub id: String,
    pub is_admin: bool,
    pub can_inspect_plays: bool,
}

pub struct RequirePlayInspector(pub AuthPlayer);

impl<S: Sync> FromRequestParts<S> for RequirePlayInspector {
    type Rejection = (StatusCode, &'static str);

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let player = AuthPlayer::from_request_parts(parts, state).await?;
        if !player.is_admin || !player.can_inspect_plays {
            return Err((StatusCode::FORBIDDEN, "play inspector access required"));
        }
        Ok(Self(player))
    }
}

pub struct RequireAdmin;

impl<S: Sync> FromRequestParts<S> for RequireAdmin {
    type Rejection = (StatusCode, &'static str);

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let player = AuthPlayer::from_request_parts(parts, state).await?;
        if !player.is_admin {
            return Err((StatusCode::FORBIDDEN, "administrator access required"));
        }
        Ok(Self)
    }
}

impl<S: Sync> FromRequestParts<S> for AuthPlayer {
    type Rejection = (StatusCode, &'static str);

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<AuthPlayer>()
            .cloned()
            .ok_or((StatusCode::UNAUTHORIZED, "not authenticated"))
    }
}

pub async fn auth_middleware(
    axum::extract::State(state): axum::extract::State<Arc<AppState>>,
    mut req: Request,
    next: Next,
) -> Result<Response, (StatusCode, String)> {
    let auth_header = req
        .headers()
        .get("Authorization")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| {
            (
                StatusCode::UNAUTHORIZED,
                "missing Authorization header".to_string(),
            )
        })?;

    let token = auth_header.strip_prefix("Bearer ").ok_or_else(|| {
        (
            StatusCode::UNAUTHORIZED,
            "invalid Authorization format".to_string(),
        )
    })?;

    let claims = validate_token(token, state.config.jwt_secret.as_bytes()).map_err(|_| {
        (
            StatusCode::UNAUTHORIZED,
            "invalid or expired token".to_string(),
        )
    })?;

    let player_id = Uuid::parse_str(&claims.sub).map_err(|_| {
        (
            StatusCode::UNAUTHORIZED,
            "invalid token subject".to_string(),
        )
    })?;

    let permissions = sqlx::query_as::<_, (bool, bool)>(
        "SELECT is_admin, can_inspect_plays FROM players WHERE id = $1",
    )
    .bind(player_id)
    .fetch_optional(&*state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let Some((is_admin, can_inspect_plays)) = permissions else {
        return Err((StatusCode::UNAUTHORIZED, "player not found".to_string()));
    };

    req.extensions_mut().insert(AuthPlayer {
        id: claims.sub,
        is_admin,
        can_inspect_plays,
    });

    Ok(next.run(req).await)
}
