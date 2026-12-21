use argon2::{
    password_hash::{PasswordHash, PasswordHasher as _, PasswordVerifier as _, SaltString},
    Algorithm, Argon2, Params, Version,
};
use clinic_domain::shared::{
    error::DomainError,
    ports::{DomainFuture, PasswordHasher},
};
use rand::rngs::OsRng;

/// Argon2id password hasher aligned with NFR-1.1 (`m=65536 KiB, t=3, p=4`).
/// Offloads CPU-heavy hashing onto Tokio's blocking thread pool so async HTTP I/O never stalls.
#[derive(Clone)]
pub struct Argon2PasswordHasher {
    m_cost_kib: u32,
    t_cost: u32,
    p_cost: u32,
}

impl Argon2PasswordHasher {
    pub fn production() -> Self {
        Self {
            m_cost_kib: 65_536,
            t_cost: 3,
            p_cost: 4,
        }
    }

    /// Lower memory/iteration parameters strictly for fast deterministic unit tests.
    pub fn for_test() -> Self {
        Self {
            m_cost_kib: 4_096,
            t_cost: 1,
            p_cost: 1,
        }
    }

    fn build_argon2(&self) -> Result<Argon2<'static>, DomainError> {
        let params = Params::new(self.m_cost_kib, self.t_cost, self.p_cost, Some(32))
            .map_err(|e| DomainError::Internal(format!("argon2 params invalid: {e}")))?;
        Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
    }
}

impl PasswordHasher for Argon2PasswordHasher {
    fn hash_password<'a>(
        &'a self,
        plaintext: &'a str,
    ) -> DomainFuture<'a, Result<String, DomainError>> {
        let pw = plaintext.to_string();
        let this = self.clone();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || {
                let argon2 = this.build_argon2()?;
                let salt = SaltString::generate(&mut OsRng);
                argon2
                    .hash_password(pw.as_bytes(), &salt)
                    .map(|h| h.to_string())
                    .map_err(|e| DomainError::Internal(format!("argon2 hash failed: {e}")))
            })
            .await
            .map_err(|e| DomainError::Internal(format!("password task join failed: {e}")))?
        })
    }

    fn verify_password<'a>(
        &'a self,
        plaintext: &'a str,
        encoded_hash: &'a str,
    ) -> DomainFuture<'a, Result<bool, DomainError>> {
        let pw = plaintext.to_string();
        let hash = encoded_hash.to_string();
        let this = self.clone();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || {
                let parsed = PasswordHash::new(&hash)
                    .map_err(|_| DomainError::Internal("corrupted password hash".to_string()))?;
                let argon2 = this.build_argon2()?;
                Ok(argon2.verify_password(pw.as_bytes(), &parsed).is_ok())
            })
            .await
            .map_err(|e| DomainError::Internal(format!("password verify join failed: {e}")))?
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn argon2id_hashes_and_verifies_password() {
        let hasher = Argon2PasswordHasher::for_test();
        let hash = hasher
            .hash_password("SuperSecretClinician!2026")
            .await
            .expect("hash");
        assert!(hash.starts_with("$argon2id$"));
        assert!(hasher
            .verify_password("SuperSecretClinician!2026", &hash)
            .await
            .expect("verify ok"));
        assert!(!hasher
            .verify_password("WrongPassword!2026", &hash)
            .await
            .expect("verify bad"));

        // Verify the Argon2id hash embedded in db/seeds/dev_seed.sql matches ClinicDemo!2026
        const DEV_SEED_HASH: &str =
            "$argon2id$v=19$m=65536,t=3,p=4$U21hcnRDbGluaWNEZXYyNg$VnWHPG0oc+4uwKWHSvLlqxHkPOhj8pz8jC5hNDig3HQ";
        assert!(hasher
            .verify_password("ClinicDemo!2026", DEV_SEED_HASH)
            .await
            .expect("verify dev seed hash"));
    }
}
