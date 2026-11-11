// [LAYER: DOMAIN]
//! Composition selection policy identifiers.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompositionPolicy {
    Direct,
    StaticBestConfiguration,
    ExistingAdaptive,
    AdaptiveComposition,
    DirectFirstAdaptive,
    OracleUpperBound,
    GlobalComposition,
    TenantScopedComposition,
    SharedTenantAdmission,
}
