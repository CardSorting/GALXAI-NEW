// [LAYER: DOMAIN]
//! Commission 9 experiment contracts grouped by report/input responsibility.

mod config;
mod contribution;
mod interaction;
mod matrix;
mod provider;

pub use config::MechanismAttributionConfig;
pub use contribution::MechanismContribution;
pub use interaction::{InteractionKind, MechanismInteractionEffect};
pub use matrix::{MechanismAttributionMatrix, MechanismAttributionReport};
pub use provider::{
    ProviderBreakEvenStudyReport, ProviderCostSweepPoint, ProviderCostSweepProfile,
};
