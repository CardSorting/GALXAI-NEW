// [LAYER: CORE]
//! Commission 11 production-economics module boundary.

mod runner;
mod types;

pub use runner::{bill_report, materialize_population};
pub use types::*;
