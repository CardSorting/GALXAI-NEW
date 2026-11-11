// [LAYER: INFRASTRUCTURE]
use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::domain::interfaces::ICredentialVault;
use crate::domain::types::{EncryptedCredential, FabricError};

#[derive(Clone)]
pub struct CredentialVault {
    master_secret: [u8; 32],
}

impl CredentialVault {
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
        plaintext_api_key: &str,
    ) -> Result<EncryptedCredential, FabricError> {
        if tenant_id.trim().is_empty()
            || shard_id.trim().is_empty()
            || plaintext_api_key.trim().is_empty()
        {
            return Err(FabricError::EncryptionError(
                "tenant_id, shard_id, and plaintext_api_key must be non-empty".to_string(),
            ));
        }
        let key_bytes = self.derive_tenant_key(tenant_id);
        let cipher = Aes256Gcm::new_from_slice(&key_bytes)
            .map_err(|e| FabricError::EncryptionError(e.to_string()))?;

        let nonce_bytes = self.generate_nonce(tenant_id, shard_id, revision);
        let nonce = Nonce::from_slice(&nonce_bytes);

        let aad = format!("tenant={tenant_id};shard={shard_id};rev={revision}");
        let payload = Payload {
            msg: plaintext_api_key.as_bytes(),
            aad: aad.as_bytes(),
        };

        let ciphertext = cipher
            .encrypt(nonce, payload)
            .map_err(|e| FabricError::EncryptionError(e.to_string()))?;

        Ok(EncryptedCredential {
            revision,
            nonce_hex: hex::encode(nonce_bytes),
            ciphertext_hex: hex::encode(ciphertext),
        })
    }

    pub fn decrypt(
        &self,
        tenant_id: &str,
        shard_id: &str,
        cred: &EncryptedCredential,
    ) -> Result<String, FabricError> {
        let key_bytes = self.derive_tenant_key(tenant_id);
        let cipher = Aes256Gcm::new_from_slice(&key_bytes)
            .map_err(|e| FabricError::EncryptionError(e.to_string()))?;

        let nonce_bytes = hex::decode(&cred.nonce_hex)
            .map_err(|e| FabricError::EncryptionError(format!("invalid nonce hex: {e}")))?;
        if nonce_bytes.len() != 12 {
            return Err(FabricError::EncryptionError(
                "invalid nonce length".to_string(),
            ));
        }
        let nonce = Nonce::from_slice(&nonce_bytes);

        let ciphertext = hex::decode(&cred.ciphertext_hex)
            .map_err(|e| FabricError::EncryptionError(format!("invalid ciphertext hex: {e}")))?;

        let aad = format!("tenant={tenant_id};shard={shard_id};rev={}", cred.revision);
        let payload = Payload {
            msg: &ciphertext,
            aad: aad.as_bytes(),
        };

        let plaintext = cipher.decrypt(nonce, payload).map_err(|_| {
            FabricError::EncryptionError(
                "authenticated decryption failed (tampered ciphertext or cross-tenant key mismatch)".to_string(),
            )
        })?;

        String::from_utf8(plaintext)
            .map_err(|e| FabricError::EncryptionError(format!("utf8 decode failed: {e}")))
    }
}

impl ICredentialVault for CredentialVault {
    fn encrypt_credential(
        &self,
        tenant_id: &str,
        shard_id: &str,
        revision: u32,
        plaintext_api_key: &str,
    ) -> Result<EncryptedCredential, FabricError> {
        self.encrypt(tenant_id, shard_id, revision, plaintext_api_key)
    }

    fn decrypt_credential(
        &self,
        tenant_id: &str,
        shard_id: &str,
        cred: &EncryptedCredential,
    ) -> Result<String, FabricError> {
        self.decrypt(tenant_id, shard_id, cred)
    }
}

pub fn sha256_hex(data: &[u8]) -> String {
    crate::plumbing::crypto::sha256_hex(data)
}

pub fn is_valid_sha256_hex(h: &str) -> bool {
    crate::plumbing::crypto::is_valid_sha256_hex(h)
}
