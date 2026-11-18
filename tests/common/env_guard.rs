// [LAYER: UI]
#![allow(dead_code)]
//! Process-wide async/sync mutex guard for integration tests that mutate env vars.

use std::sync::OnceLock;

use tokio::sync::{Mutex, MutexGuard};

pub fn env_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

pub struct InternalSecretGuard {
    _lock: MutexGuard<'static, ()>,
}

impl InternalSecretGuard {
    pub async fn new(secret: &str) -> Self {
        let lock = env_lock().lock().await;
        std::env::set_var("GALXAI_INTERNAL_SECRET", secret);
        Self { _lock: lock }
    }

    pub async fn cleared() -> Self {
        let lock = env_lock().lock().await;
        std::env::remove_var("GALXAI_INTERNAL_SECRET");
        Self { _lock: lock }
    }
}

impl Drop for InternalSecretGuard {
    fn drop(&mut self) {
        std::env::remove_var("GALXAI_INTERNAL_SECRET");
    }
}

pub struct WebhookSecretGuard {
    _lock: MutexGuard<'static, ()>,
}

impl WebhookSecretGuard {
    pub async fn new(stripe_secret: &str, adyen_key_hex: &str) -> Self {
        let lock = env_lock().lock().await;
        std::env::set_var("GALXAI_STRIPE_WEBHOOK_SECRET", stripe_secret);
        std::env::set_var("GALXAI_ADYEN_HMAC_KEY", adyen_key_hex);
        Self { _lock: lock }
    }

    pub async fn cleared() -> Self {
        let lock = env_lock().lock().await;
        std::env::remove_var("GALXAI_STRIPE_WEBHOOK_SECRET");
        std::env::remove_var("GALXAI_ADYEN_HMAC_KEY");
        Self { _lock: lock }
    }
}

impl Drop for WebhookSecretGuard {
    fn drop(&mut self) {
        std::env::remove_var("GALXAI_STRIPE_WEBHOOK_SECRET");
        std::env::remove_var("GALXAI_ADYEN_HMAC_KEY");
    }
}
