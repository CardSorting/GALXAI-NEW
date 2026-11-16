// [LAYER: PLUMBING]
//! Pure cryptographic primitives: AES-256-GCM authenticated tenant-bound encryption,
//! SHA-256 content hashing, and constant-time equality verification.

use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::OnceLock;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CryptoError {
    #[error("invalid cryptographic input: {0}")]
    InvalidInput(String),
    #[error("authenticated encryption/decryption failed: {0}")]
    CipherFailure(String),
}

/// Pure encrypted credential envelope holding revision, nonce, and ciphertext.
/// Does not serialize `nonce_hex` or `ciphertext_hex` when rendered to external JSON responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptedEnvelope {
    pub revision: u32,
    #[serde(default, skip_serializing)]
    pub nonce_hex: String,
    #[serde(default, skip_serializing)]
    pub ciphertext_hex: String,
}

/// Stateless, tenant-isolated AES-256-GCM credential vault.
#[derive(Debug, Clone)]
pub struct AesGcmVault {
    master_secret: [u8; 32],
}

impl AesGcmVault {
    pub fn new(secret_phrase: &str) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(secret_phrase.as_bytes());
        let digest = hasher.finalize();
        let mut master_secret = [0u8; 32];
        master_secret.copy_from_slice(&digest);
        Self { master_secret }
    }

    fn derive_tenant_key(&self, tenant_id: &str) -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update(self.master_secret);
        hasher.update(b":tenant_key:");
        hasher.update(tenant_id.as_bytes());
        let digest = hasher.finalize();
        let mut key = [0u8; 32];
        key.copy_from_slice(&digest);
        key
    }

    fn generate_nonce(&self, tenant_id: &str, shard_id: &str, revision: u32) -> [u8; 12] {
        let mut hasher = Sha256::new();
        hasher.update(self.master_secret);
        hasher.update(b":nonce:");
        hasher.update(Uuid::new_v4().as_bytes());
        hasher.update(b":");
        hasher.update(tenant_id.as_bytes());
        hasher.update(b":");
        hasher.update(shard_id.as_bytes());
        hasher.update(b":");
        hasher.update(revision.to_be_bytes());
        let digest = hasher.finalize();
        let mut nonce = [0u8; 12];
        nonce.copy_from_slice(&digest[..12]);
        nonce
    }

    pub fn encrypt(
        &self,
        tenant_id: &str,
        shard_id: &str,
        revision: u32,
        plaintext: &str,
    ) -> Result<EncryptedEnvelope, CryptoError> {
        if tenant_id.trim().is_empty() || shard_id.trim().is_empty() || plaintext.trim().is_empty()
        {
            return Err(CryptoError::InvalidInput(
                "tenant_id, shard_id, and plaintext_api_key must be non-empty".to_string(),
            ));
        }

        let key_bytes = self.derive_tenant_key(tenant_id);
        let cipher = Aes256Gcm::new_from_slice(&key_bytes)
            .map_err(|e| CryptoError::CipherFailure(e.to_string()))?;

        let nonce_bytes = self.generate_nonce(tenant_id, shard_id, revision);
        let nonce = Nonce::from_slice(&nonce_bytes);

        let aad = format!("tenant={tenant_id};shard={shard_id};rev={revision}");
        let payload = Payload {
            msg: plaintext.as_bytes(),
            aad: aad.as_bytes(),
        };

        let ciphertext = cipher
            .encrypt(nonce, payload)
            .map_err(|e| CryptoError::CipherFailure(e.to_string()))?;

        Ok(EncryptedEnvelope {
            revision,
            nonce_hex: hex::encode(nonce_bytes),
            ciphertext_hex: hex::encode(ciphertext),
        })
    }

    pub fn decrypt(
        &self,
        tenant_id: &str,
        shard_id: &str,
        envelope: &EncryptedEnvelope,
    ) -> Result<String, CryptoError> {
        let key_bytes = self.derive_tenant_key(tenant_id);
        let cipher = Aes256Gcm::new_from_slice(&key_bytes)
            .map_err(|e| CryptoError::CipherFailure(e.to_string()))?;

        let nonce_bytes = hex::decode(&envelope.nonce_hex)
            .map_err(|e| CryptoError::InvalidInput(format!("invalid nonce hex: {e}")))?;
        if nonce_bytes.len() != 12 {
            return Err(CryptoError::InvalidInput(
                "invalid nonce length".to_string(),
            ));
        }
        let nonce = Nonce::from_slice(&nonce_bytes);

        let ciphertext = hex::decode(&envelope.ciphertext_hex)
            .map_err(|e| CryptoError::InvalidInput(format!("invalid ciphertext hex: {e}")))?;

        let aad = format!(
            "tenant={tenant_id};shard={shard_id};rev={}",
            envelope.revision
        );
        let payload = Payload {
            msg: &ciphertext,
            aad: aad.as_bytes(),
        };

        let plaintext = cipher.decrypt(nonce, payload).map_err(|_| {
            CryptoError::CipherFailure(
                "authenticated decryption failed (tampered ciphertext or cross-tenant key mismatch)"
                    .to_string(),
            )
        })?;

        String::from_utf8(plaintext)
            .map_err(|e| CryptoError::InvalidInput(format!("utf8 decode failed: {e}")))
    }
}

/// Computes the hex-encoded SHA-256 digest of a byte slice.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}

/// Validates whether a string is a valid 64-character hexadecimal SHA-256 digest.
pub fn is_valid_sha256_hex(h: &str) -> bool {
    h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit())
}

/// Constant-time byte comparison to mitigate timing side-channel attacks on bearer tokens.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

const PASSWORD_KDF_V1_ROUNDS: usize = 10_000;
const ARGON2_M_COST_KIB: u32 = 19_456;
const ARGON2_T_COST: u32 = 2;
const ARGON2_P_COST: u32 = 1;

fn argon2id_engine() -> Result<Argon2<'static>, CryptoError> {
    let params = Params::new(ARGON2_M_COST_KIB, ARGON2_T_COST, ARGON2_P_COST, None)
        .map_err(|e| CryptoError::CipherFailure(format!("invalid argon2 params: {e}")))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

fn stretch_password_v1(salt_bytes: &[u8], password: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"galxai-pwd-v1:");
    hasher.update(salt_bytes);
    hasher.update(b":");
    hasher.update(password.as_bytes());
    let mut state: [u8; 32] = hasher.finalize().into();

    for round in 0..PASSWORD_KDF_V1_ROUNDS {
        let mut h = Sha256::new();
        h.update(state);
        h.update(salt_bytes);
        h.update((round as u32).to_be_bytes());
        state = h.finalize().into();
    }
    hex::encode(state)
}

fn verify_password_v1(password: &str, stored: &str) -> bool {
    let mut parts = stored.split('$');
    let Some(version) = parts.next() else {
        return false;
    };
    let Some(salt_hex) = parts.next() else {
        return false;
    };
    let Some(expected_hex) = parts.next() else {
        return false;
    };
    if version != "v1" || parts.next().is_some() {
        return false;
    }
    let Ok(salt_bytes) = hex::decode(salt_hex) else {
        return false;
    };
    if salt_bytes.len() != 16 {
        return false;
    }
    let actual_hex = stretch_password_v1(&salt_bytes, password);
    constant_time_eq(actual_hex.as_bytes(), expected_hex.as_bytes())
}

/// Generates a memory-hard OWASP Argon2id password hash (`$argon2id$v=19$m=19456,t=2,p=1$...`).
pub fn hash_password_salted(password: &str) -> Result<String, CryptoError> {
    if password.len() < 8 {
        return Err(CryptoError::InvalidInput(
            "password must be at least 8 characters".to_string(),
        ));
    }
    let salt_entropy = Uuid::new_v4();
    let salt = SaltString::encode_b64(salt_entropy.as_bytes())
        .map_err(|e| CryptoError::CipherFailure(format!("salt encoding failed: {e}")))?;
    let engine = argon2id_engine()?;
    engine
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| CryptoError::CipherFailure(format!("argon2id hash failed: {e}")))
}

/// Verifies a candidate password against either an Argon2id PHC hash or legacy `v1$` hash.
pub fn verify_password_salted(password: &str, stored: &str) -> bool {
    if stored.starts_with("$argon2") {
        let Ok(parsed) = PasswordHash::new(stored) else {
            return false;
        };
        return Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok();
    }
    if stored.starts_with("v1$") {
        return verify_password_v1(password, stored);
    }
    false
}

/// Returns true when a stored hash uses a legacy format or weaker parameters than current policy.
pub fn needs_password_rehash(stored: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(stored) else {
        return true;
    };
    if parsed.algorithm.as_str() != "argon2id" {
        return true;
    }
    let m_ok = parsed
        .params
        .get_decimal("m")
        .is_some_and(|m| m >= ARGON2_M_COST_KIB);
    let t_ok = parsed
        .params
        .get_decimal("t")
        .is_some_and(|t| t >= ARGON2_T_COST);
    let p_ok = parsed
        .params
        .get_decimal("p")
        .is_some_and(|p| p >= ARGON2_P_COST);
    !(m_ok && t_ok && p_ok)
}

/// Executes an Argon2id dummy verification to equalize timing on unknown-email logins.
pub fn constant_time_dummy_verify(password: &str) {
    static DUMMY_HASH: OnceLock<String> = OnceLock::new();
    let dummy = DUMMY_HASH.get_or_init(|| {
        hash_password_salted("galxai-dummy-timing-guard-2026")
            .unwrap_or_else(|_| "$argon2id$v=19$m=19456,t=2,p=1$AAAAAAAAAAAAAAAAAAAAAA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".to_string())
    });
    let _ = verify_password_salted(password, dummy);
}

/// Generates a 256-bit cryptographically random session token with a namespace prefix.
pub fn random_session_token(prefix: &str) -> String {
    format!(
        "{}{}{}",
        prefix,
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn salted_password_hash_verifies_and_rejects_mismatch() {
        let h1 = hash_password_salted("ZenithOps#2026").expect("valid password");
        let h2 = hash_password_salted("ZenithOps#2026").expect("valid password");
        assert!(h1.starts_with("$argon2id$"));
        assert_ne!(h1, h2, "per-user random salts must produce distinct hashes");
        assert!(verify_password_salted("ZenithOps#2026", &h1));
        assert!(!verify_password_salted("WrongPassword!", &h1));
        assert!(!needs_password_rehash(&h1));
        assert!(hash_password_salted("short").is_err());

        // Verify legacy v1 hash remains verifiable and triggers progressive upgrade
        let salt = [7u8; 16];
        let legacy = format!(
            "v1${}${}",
            hex::encode(salt),
            stretch_password_v1(&salt, "LegacyPass#1")
        );
        assert!(verify_password_salted("LegacyPass#1", &legacy));
        assert!(!verify_password_salted("Wrong!", &legacy));
        assert!(needs_password_rehash(&legacy));
    }
}
