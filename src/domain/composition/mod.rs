// [LAYER: DOMAIN]
//! Commission 10 adaptive composition experiment contracts.

mod correctness;
mod decision;
mod matrix;
mod policy;
mod run;
mod tenant;

pub use correctness::{
    BroccoliDbCorrectnessResult, CasCorrectnessResult, MechanismCorrectnessReport,
};
pub use decision::{CompositionDecisionRecord, CompositionEvidence};
pub use matrix::{CompositionExperimentReport, CompositionStudyMatrix};
pub use policy::CompositionPolicy;
pub use run::{CompositionPolicyRunReport, CompositionTransitionMetrics};
pub use tenant::{TenantCompositionReport, TenantMechanismAdmission};
