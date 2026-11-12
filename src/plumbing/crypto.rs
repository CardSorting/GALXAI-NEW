// [LAYER: PLUMBING]
//! Pure cryptographic primitives: AES-256-GCM authenticated tenant-bound encryption,
//! SHA-256 content hashing, and constant-time equality verification.

use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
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
