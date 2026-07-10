//! Stateless authn: validate a Cognito **id_token** against the pool's JWKS.
//!
//! The browser holds its id_token (from the token handler's /auth/token) and
//! sends it as `Authorization: Bearer …`. We verify RS256 signature against
//! the pool's published keys, and the standard claims (iss, aud, exp,
//! token_use=id). No session-table coupling — the API is a pure function of
//! (token, body). JWKS is fetched once per warm container and re-fetched on an
//! unknown `kid` (key rotation).

use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{DecodingKey, Validation, decode, decode_header};
use serde::Deserialize;
use std::sync::RwLock;

#[derive(Debug, Deserialize)]
pub struct Claims {
    pub sub: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default, rename = "cognito:groups")]
    pub groups: Vec<String>,
    #[serde(default, rename = "custom:characterSlug")]
    pub character_slug: Option<String>,
}

impl Claims {
    pub fn is_gm(&self) -> bool {
        self.groups.iter().any(|g| g == "gm")
    }
    /// May this identity read/write the given character?
    pub fn may_touch(&self, slug: &str) -> bool {
        self.is_gm() || self.character_slug.as_deref() == Some(slug)
    }
    pub fn who(&self) -> String {
        self.email.clone().unwrap_or_else(|| self.sub.clone())
    }
}

pub struct Verifier {
    issuer: String,
    jwks_url: String,
    audience: String,
    http: reqwest::Client,
    jwks: RwLock<JwkSet>,
}

#[derive(Debug)]
pub enum AuthError {
    Missing,
    Invalid(String),
}

impl Verifier {
    pub async fn new(pool_id: &str, client_id: &str) -> Result<Self, String> {
        let region = pool_id.split('_').next().unwrap_or("us-east-1");
        let issuer = format!("https://cognito-idp.{region}.amazonaws.com/{pool_id}");
        let jwks_url = format!("{issuer}/.well-known/jwks.json");
        let http = reqwest::Client::new();
        let jwks: JwkSet = http.get(&jwks_url).send().await.map_err(|e| e.to_string())?
            .json().await.map_err(|e| e.to_string())?;
        Ok(Verifier {
            issuer,
            jwks_url,
            audience: client_id.to_string(),
            http,
            jwks: RwLock::new(jwks),
        })
    }

    async fn refresh_jwks(&self) -> Result<(), String> {
        let fresh: JwkSet = self.http.get(&self.jwks_url).send().await.map_err(|e| e.to_string())?
            .json().await.map_err(|e| e.to_string())?;
        *self.jwks.write().unwrap() = fresh;
        Ok(())
    }

    /// Verify `Authorization: Bearer <id_token>` and return its claims.
    pub async fn verify(&self, bearer: Option<&str>) -> Result<Claims, AuthError> {
        let token = bearer
            .and_then(|h| h.strip_prefix("Bearer ").or_else(|| h.strip_prefix("bearer ")))
            .ok_or(AuthError::Missing)?;

        let header = decode_header(token).map_err(|e| AuthError::Invalid(e.to_string()))?;
        let kid = header.kid.ok_or_else(|| AuthError::Invalid("no kid".into()))?;

        // Find the key; refresh once if the kid is unknown (rotation).
        let mut jwk = self.jwks.read().unwrap().find(&kid).cloned();
        if jwk.is_none() {
            self.refresh_jwks().await.map_err(AuthError::Invalid)?;
            jwk = self.jwks.read().unwrap().find(&kid).cloned();
        }
        let jwk = jwk.ok_or_else(|| AuthError::Invalid("unknown signing key".into()))?;
        let key = DecodingKey::from_jwk(&jwk).map_err(|e| AuthError::Invalid(e.to_string()))?;

        let mut val = Validation::new(jsonwebtoken::Algorithm::RS256);
        val.set_issuer(&[&self.issuer]);
        val.set_audience(&[&self.audience]);
        // token_use is Cognito-specific; check it after decode.

        #[derive(Deserialize)]
        struct WithUse {
            token_use: String,
            #[serde(flatten)]
            claims: Claims,
        }
        let data = decode::<WithUse>(token, &key, &val)
            .map_err(|e| AuthError::Invalid(e.to_string()))?;
        if data.claims.token_use != "id" {
            return Err(AuthError::Invalid("not an id_token".into()));
        }
        Ok(data.claims.claims)
    }
}
