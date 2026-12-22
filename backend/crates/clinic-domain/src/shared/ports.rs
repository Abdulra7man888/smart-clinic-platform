use crate::shared::auth::{AccessTokenClaims, GuestSessionClaims, MfaChallengeClaims};
use crate::shared::error::DomainError;
use std::future::Future;
use std::pin::Pin;
use uuid::Uuid;

pub type DomainFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Segregated password hashing port (Argon2id in `clinic-infra`).
pub trait PasswordHasher: Send + Sync {
    fn hash_password<'a>(
        &'a self,
        plaintext: &'a str,
    ) -> DomainFuture<'a, Result<String, DomainError>>;
    fn verify_password<'a>(
        &'a self,
        plaintext: &'a str,
        encoded_hash: &'a str,
    ) -> DomainFuture<'a, Result<bool, DomainError>>;
}

/// Segregated Ed25519 JWT signing & verification port.
pub trait TokenSigner: Send + Sync {
    fn mint_access_token(&self, claims: &AccessTokenClaims) -> Result<String, DomainError>;
    fn verify_access_token(&self, token: &str) -> Result<AccessTokenClaims, DomainError>;
    fn mint_mfa_challenge(&self, claims: &MfaChallengeClaims) -> Result<String, DomainError>;
    fn verify_mfa_challenge(&self, token: &str) -> Result<MfaChallengeClaims, DomainError>;
    fn mint_guest_session_token(&self, claims: &GuestSessionClaims) -> Result<String, DomainError>;
    fn verify_guest_session_token(&self, token: &str) -> Result<GuestSessionClaims, DomainError>;
    fn access_ttl_seconds(&self) -> u64;
    fn refresh_ttl_seconds(&self) -> u64;
    fn issuer(&self) -> &str;
}

/// Segregated RFC 6238 TOTP & recovery backup-code port.
pub trait TotpService: Send + Sync {
    fn generate_secret(&self) -> Vec<u8>;
    fn provisioning_uri(&self, secret: &[u8], account_label: &str) -> String;
    fn mask_secret(&self, secret: &[u8]) -> String;
    fn verify_code(&self, secret: &[u8], code: &str, now_unix: u64) -> bool;
    fn generate_backup_codes(&self, count: usize) -> Vec<String>;
}

/// GCRA rate-limiting decision returned in O(1) time and O(1) space.
#[derive(Debug, Clone, Copy)]
pub struct RateLimitDecision {
    pub allowed: bool,
    pub retry_after_seconds: u64,
}

/// Segregated GCRA rate-limiting port (Redis Lua primary + bounded in-memory fallback).
pub trait RateLimiter: Send + Sync {
    fn check_gcra<'a>(
        &'a self,
        key: &'a str,
        rate_per_window: u64,
        window_seconds: u64,
        burst: u64,
    ) -> DomainFuture<'a, RateLimitDecision>;
}

/// Segregated revocation & read-through cache port (Redis primary + resilient fallback).
pub trait CacheStore: Send + Sync {
    fn is_healthy<'a>(&'a self) -> DomainFuture<'a, bool>;
    fn revoke_jti<'a>(&'a self, jti: Uuid, ttl_seconds: u64) -> DomainFuture<'a, ()>;
    /// Returns `Some(true)` if revoked, `Some(false)` if cache healthy and not revoked,
    /// or `None` if Redis is unavailable (signaling caller to fall back to PostgreSQL).
    fn is_jti_revoked<'a>(&'a self, jti: Uuid) -> DomainFuture<'a, Option<bool>>;
    fn revoke_session<'a>(&'a self, session_id: Uuid, ttl_seconds: u64) -> DomainFuture<'a, ()>;
    fn is_session_revoked<'a>(&'a self, session_id: Uuid) -> DomainFuture<'a, Option<bool>>;
    fn mark_break_glass_revoked<'a>(
        &'a self,
        break_glass_id: Uuid,
        ttl_seconds: u64,
    ) -> DomainFuture<'a, ()>;
    fn is_break_glass_revoked<'a>(&'a self, break_glass_id: Uuid)
        -> DomainFuture<'a, Option<bool>>;
    fn get_string<'a>(&'a self, key: &'a str) -> DomainFuture<'a, Option<String>>;
    fn set_string<'a>(
        &'a self,
        key: &'a str,
        value: String,
        ttl_seconds: u64,
    ) -> DomainFuture<'a, ()>;
    fn delete_prefix<'a>(&'a self, prefix: &'a str) -> DomainFuture<'a, ()>;
}

/// Verified identity returned by an OIDC PKCE provider (Apple / Google / Microsoft / ClinicSSO).
#[derive(Debug, Clone)]
pub struct VerifiedSsoIdentity {
    pub provider: String,
    pub subject_id: String,
    pub email: Option<String>,
    pub full_name: String,
}

/// Segregated OIDC PKCE SSO exchange port (`SSO_ADAPTER_MODE=mock` locally, live OIDC in prod).
pub trait SsoExchangeAdapter: Send + Sync {
    fn exchange_pkce<'a>(
        &'a self,
        provider: &'a str,
        authorization_code: &'a str,
        code_verifier: &'a str,
        redirect_uri: &'a str,
    ) -> DomainFuture<'a, Result<VerifiedSsoIdentity, DomainError>>;
}
