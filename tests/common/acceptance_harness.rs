// [LAYER: UI]
#![allow(dead_code)]
use chrono::Utc;
use galxai::domain::{Capability, ModelEvidence};
use galxai::execution::HeavensFabric;

pub fn make_evidence(model: &str, caps: &[Capability]) -> ModelEvidence {
    ModelEvidence {
        model_id: model.to_string(),
        capabilities: caps.iter().copied().collect(),
        verified_at: Utc::now(),
        expires_at: None,
    }
}

pub fn setup_tenant_a(fabric: &HeavensFabric) {
    fabric
        .ledger
        .register_tenant_token("tenant_A", "token_tenant_A");
    fabric
        .ledger
        .register_tenant_token("tenant_B", "token_tenant_B");
}
