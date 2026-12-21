use clinic_domain::shared::{
    auth::{AccessTokenClaims, MfaChallengeClaims},
    error::DomainError,
    ports::TokenSigner,
};
use ed25519_dalek::{
    pkcs8::{DecodePrivateKey, EncodePrivateKey},
    SigningKey,
};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation};
use rand::rngs::OsRng;

fn decode_pem_to_der(pem: &str) -> Result<Vec<u8>, DomainError> {
    let body: String = pem
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("-----"))
        .collect();
    data_encoding::BASE64
        .decode(body.as_bytes())
        .map_err(|e| DomainError::Internal(format!("invalid PEM base64 encoding: {e}")))
}

/// Ed25519 (`EdDSA`) JWT signer & verifier (15-min Access JWTs + 5-min MFA challenges).
#[derive(Clone)]
pub struct Ed25519TokenSigner {
    encoding_key: EncodingKey,
    decoding_key: DecodingKey,
    issuer: String,
    access_ttl_seconds: u64,
    refresh_ttl_seconds: u64,
}

impl Ed25519TokenSigner {
    pub fn from_pem_or_ephemeral(
        private_key_pem: Option<&str>,
        app_env: &str,
        issuer: String,
        access_ttl_seconds: u64,
        refresh_ttl_seconds: u64,
    ) -> Result<Self, DomainError> {
        let signing_key = match private_key_pem {
            Some(pem) => {
                let der = decode_pem_to_der(pem)?;
                SigningKey::from_pkcs8_der(&der).map_err(|e| {
                    DomainError::Internal(format!(
                        "invalid JWT_PRIVATE_KEY_PEM (PKCS8 Ed25519): {e}"
                    ))
                })?
            }
            None => {
                if app_env == "production" {
                    return Err(DomainError::Internal(
                        "JWT_PRIVATE_KEY_PEM must be set in production".to_string(),
                    ));
                }
                SigningKey::generate(&mut OsRng)
            }
        };

        let pkcs8_der = signing_key
            .to_pkcs8_der()
            .map_err(|e| DomainError::Internal(format!("ed25519 pkcs8 encode failed: {e}")))?;
        let pub_raw = signing_key.verifying_key().to_bytes();

        let encoding_key = EncodingKey::from_ed_der(pkcs8_der.as_bytes());
        let decoding_key = DecodingKey::from_ed_der(&pub_raw);

        Ok(Self {
            encoding_key,
            decoding_key,
            issuer,
            access_ttl_seconds,
            refresh_ttl_seconds,
        })
    }

    fn validation(&self) -> Validation {
        let mut validation = Validation::new(Algorithm::EdDSA);
        validation.set_issuer(&[self.issuer.as_str()]);
        validation.validate_exp = true;
        validation.leeway = 5;
        validation
    }
}

impl TokenSigner for Ed25519TokenSigner {
    fn mint_access_token(&self, claims: &AccessTokenClaims) -> Result<String, DomainError> {
        jsonwebtoken::encode(&Header::new(Algorithm::EdDSA), claims, &self.encoding_key)
            .map_err(|e| DomainError::Internal(format!("jwt encode failed: {e}")))
    }

    fn verify_access_token(&self, token: &str) -> Result<AccessTokenClaims, DomainError> {
        let data = jsonwebtoken::decode::<AccessTokenClaims>(
            token,
            &self.decoding_key,
            &self.validation(),
        )
        .map_err(|e| match e.kind() {
            jsonwebtoken::errors::ErrorKind::ExpiredSignature => {
                DomainError::UnauthorizedWithReason {
                    detail: "Access token expired".to_string(),
                    reason: "TOKEN_EXPIRED",
                }
            }
            _ => DomainError::Unauthorized("Invalid access token".to_string()),
        })?;
        Ok(data.claims)
    }

    fn mint_mfa_challenge(&self, claims: &MfaChallengeClaims) -> Result<String, DomainError> {
        jsonwebtoken::encode(&Header::new(Algorithm::EdDSA), claims, &self.encoding_key)
            .map_err(|e| DomainError::Internal(format!("mfa jwt encode failed: {e}")))
    }

    fn verify_mfa_challenge(&self, token: &str) -> Result<MfaChallengeClaims, DomainError> {
        let data = jsonwebtoken::decode::<MfaChallengeClaims>(
            token,
            &self.decoding_key,
            &self.validation(),
        )
        .map_err(|_| DomainError::Unauthorized("Invalid or expired MFA challenge".to_string()))?;
        if data.claims.purpose != "mfa_challenge" {
            return Err(DomainError::Unauthorized(
                "Invalid MFA challenge token".to_string(),
            ));
        }
        Ok(data.claims)
    }

    fn access_ttl_seconds(&self) -> u64 {
        self.access_ttl_seconds
    }

    fn refresh_ttl_seconds(&self) -> u64 {
        self.refresh_ttl_seconds
    }

    fn issuer(&self) -> &str {
        &self.issuer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use clinic_domain::shared::auth::ActorRole;
    use uuid::Uuid;

    #[test]
    fn ed25519_access_jwt_round_trip() {
        let signer = Ed25519TokenSigner::from_pem_or_ephemeral(
            None,
            "test",
            "smart-clinic-test".to_string(),
            900,
            2_592_000,
        )
        .expect("signer");

        let now = Utc::now().timestamp();
        let claims = AccessTokenClaims {
            sub: Uuid::now_v7(),
            sid: Uuid::now_v7(),
            jti: Uuid::now_v7(),
            iss: signer.issuer().to_string(),
            iat: now,
            exp: now + 900,
            role: ActorRole::Doctor,
            clinic_ids: vec![Uuid::now_v7()],
            is_platform_admin: false,
            patient_id: None,
            doctor_id: Some(Uuid::now_v7()),
            mfa: true,
        };

        let token = signer.mint_access_token(&claims).expect("mint");
        let verified = signer.verify_access_token(&token).expect("verify");
        assert_eq!(verified.sub, claims.sub);
        assert_eq!(verified.role, ActorRole::Doctor);
        assert!(verified.mfa);
    }
}
