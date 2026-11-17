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

/// Constant-time byte comparison to mitigate timing side-channel attacks on secrets/tokens.
/// Equalizes input lengths via keyed HMAC-SHA256 digests so comparison avoids length early-returns.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    const CT_DOMAIN_KEY: &[u8] = b"galxai-constant-time-eq-v1";
    let ha = hmac_sha256(CT_DOMAIN_KEY, a);
    let hb = hmac_sha256(CT_DOMAIN_KEY, b);
    let mut diff = ((a.len() ^ b.len()) != 0) as u8;
    for i in 0..32 {
        diff |= ha[i] ^ hb[i];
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

fn verify_password_pbkdf2(password: &str, stored: &str) -> bool {
    const MAX_PBKDF2_ITERATIONS: u32 = 500_000;
    let mut parts = stored.split('$');
    let Some("pbkdf2") = parts.next() else {
        return false;
    };
    let Some(iter_str) = parts.next() else {
        return false;
    };
    let Some(salt_hex) = parts.next() else {
        return false;
    };
    let Some(expected_hex) = parts.next() else {
        return false;
    };
    if parts.next().is_some() {
        return false;
    }
    let Ok(iterations) = iter_str.parse::<u32>() else {
        return false;
    };
    if iterations == 0 || iterations > MAX_PBKDF2_ITERATIONS {
        return false;
    }
    let Ok(salt_bytes) = hex::decode(salt_hex) else {
        return false;
    };
    if salt_bytes.is_empty() || expected_hex.len() != 64 {
        return false;
    }
    let mut block_input = Vec::with_capacity(salt_bytes.len() + 4);
    block_input.extend_from_slice(&salt_bytes);
    block_input.extend_from_slice(&1u32.to_be_bytes());
    let mut u = hmac_sha256(password.as_bytes(), &block_input);
    let mut t = u;
    for _ in 1..iterations {
        u = hmac_sha256(password.as_bytes(), &u);
        for (dst, src) in t.iter_mut().zip(u.iter()) {
            *dst ^= *src;
        }
    }
    let actual_hex = hex::encode(t);
    constant_time_eq(
        actual_hex.as_bytes(),
        expected_hex.to_ascii_lowercase().as_bytes(),
    )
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

/// Verifies a candidate password against an Argon2id PHC hash, Edge `pbkdf2$` hash, or legacy `v1$` hash.
pub fn verify_password_salted(password: &str, stored: &str) -> bool {
    if stored.starts_with("$argon2") {
        let Ok(parsed) = PasswordHash::new(stored) else {
            return false;
        };
        return Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok();
    }
    if stored.starts_with("pbkdf2$") {
        return verify_password_pbkdf2(password, stored);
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

/// Computes RFC 2104 HMAC-SHA256 over `data` using `key`.
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut k_pad = [0u8; 64];
    if key.len() > 64 {
        let mut h = Sha256::new();
        h.update(key);
        k_pad[..32].copy_from_slice(&h.finalize());
    } else {
        k_pad[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= k_pad[i];
        opad[i] ^= k_pad[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_digest = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_digest);
    outer.finalize().into()
}

/// Encodes arbitrary bytes into standard Base64 (RFC 4648).
pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Verifies a Stripe `Stripe-Signature` header (`t=<unix>,v1=<hex>,...`) against raw wire body bytes.
pub fn verify_stripe_webhook_signature(
    secret: &str,
    signature_header: &str,
    raw_body: &[u8],
    now_unix: i64,
    tolerance_secs: i64,
) -> Result<(), CryptoError> {
    if secret.trim().is_empty() {
        return Err(CryptoError::InvalidInput(
            "stripe webhook secret must be non-empty".to_string(),
        ));
    }
    let mut timestamp: Option<i64> = None;
    let mut v1_sigs: Vec<String> = Vec::new();
    for part in signature_header.split(',') {
        let trimmed = part.trim();
        if let Some(ts) = trimmed.strip_prefix("t=") {
            timestamp = ts.parse::<i64>().ok();
        } else if let Some(sig) = trimmed.strip_prefix("v1=") {
            v1_sigs.push(sig.to_ascii_lowercase());
        }
    }
    let ts = timestamp.ok_or_else(|| {
        CryptoError::InvalidInput("missing timestamp in Stripe-Signature header".to_string())
    })?;
    if tolerance_secs > 0 && now_unix.abs_diff(ts) > tolerance_secs as u64 {
        return Err(CryptoError::CipherFailure(
            "Stripe-Signature timestamp outside replay tolerance window".to_string(),
        ));
    }
    if v1_sigs.is_empty() {
        return Err(CryptoError::InvalidInput(
            "missing v1 signature in Stripe-Signature header".to_string(),
        ));
    }

    let mut signed_payload = Vec::with_capacity(32 + raw_body.len());
    signed_payload.extend_from_slice(ts.to_string().as_bytes());
    signed_payload.push(b'.');
    signed_payload.extend_from_slice(raw_body);
    let expected_hex = hex::encode(hmac_sha256(secret.as_bytes(), &signed_payload));

    if v1_sigs
        .iter()
        .any(|sig| constant_time_eq(sig.as_bytes(), expected_hex.as_bytes()))
    {
        Ok(())
    } else {
        Err(CryptoError::CipherFailure(
            "Stripe-Signature HMAC verification failed".to_string(),
        ))
    }
}

/// Verifies an Adyen HMAC-SHA256 webhook signature (Base64-encoded) against raw wire body bytes.
/// Accepts either a hex-encoded Adyen HMAC key or a raw UTF-8 secret string.
pub fn verify_adyen_webhook_hmac(
    hmac_key: &str,
    signature_header_b64: &str,
    raw_body: &[u8],
) -> Result<(), CryptoError> {
    let trimmed_key = hmac_key.trim();
    if trimmed_key.is_empty() {
        return Err(CryptoError::InvalidInput(
            "adyen hmac key must be non-empty".to_string(),
        ));
    }
    let sig_trimmed = signature_header_b64.trim();
    if sig_trimmed.is_empty() {
        return Err(CryptoError::InvalidInput(
            "missing Adyen HMAC signature header".to_string(),
        ));
    }
    let key_bytes =
        if trimmed_key.len() % 2 == 0 && trimmed_key.bytes().all(|b| b.is_ascii_hexdigit()) {
            hex::decode(trimmed_key).unwrap_or_else(|_| trimmed_key.as_bytes().to_vec())
        } else {
            trimmed_key.as_bytes().to_vec()
        };
    let expected_b64 = base64_encode(&hmac_sha256(&key_bytes, raw_body));
    if constant_time_eq(sig_trimmed.as_bytes(), expected_b64.as_bytes()) {
        Ok(())
    } else {
        Err(CryptoError::CipherFailure(
            "Adyen HMAC signature verification failed".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stripe_and_adyen_hmac_webhook_signatures_verify_and_reject_tampering() {
        let body = br#"{"event_id":"evt_1","order_id":"ord_1","status":"paid"}"#;
        let secret = "whsec_test_stripe_secret";
        let ts = 1_760_000_000i64;
        let mut payload = format!("{ts}.").into_bytes();
        payload.extend_from_slice(body);
        let sig_hex = hex::encode(hmac_sha256(secret.as_bytes(), &payload));
        let header = format!("t={ts},v1={sig_hex}");

        assert!(verify_stripe_webhook_signature(secret, &header, body, ts + 10, 300).is_ok());
        assert!(verify_stripe_webhook_signature(secret, &header, body, ts + 999, 300).is_err());
        assert!(verify_stripe_webhook_signature(secret, &header, b"{}", ts + 10, 300).is_err());
        assert!(verify_stripe_webhook_signature("wrong", &header, body, ts + 10, 300).is_err());

        let adyen_key_hex = hex::encode(b"adyen-secret-key-bytes-01234567");
        let adyen_key_bytes = hex::decode(&adyen_key_hex).unwrap();
        let adyen_sig = base64_encode(&hmac_sha256(&adyen_key_bytes, body));
        assert!(verify_adyen_webhook_hmac(&adyen_key_hex, &adyen_sig, body).is_ok());
        assert!(verify_adyen_webhook_hmac(&adyen_key_hex, &adyen_sig, b"tampered").is_err());
    }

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
        // Verify Edge PBKDF2-HMAC-SHA256 hash verifies and triggers progressive Argon2id rehash
        let edge_hash = concat!(
            "pbkdf2$10000$000102030405060708090a0b0c0d0e0f$",
            "fa27d6c4e48296b26677fa539922badfbdc8e8879e01d4ae2ce2b2ddf603bb68"
        );
        assert!(verify_password_salted("ZenithOps#2026", edge_hash));
        assert!(!verify_password_salted("Wrong!", edge_hash));
        assert!(needs_password_rehash(edge_hash));
    }
}
