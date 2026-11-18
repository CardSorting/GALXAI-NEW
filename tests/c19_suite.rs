// [LAYER: UI]
//! Consolidated Commission 19 isolation & fault-containment test suite.

#[path = "common/c19_harness.rs"]
pub mod c19_harness;

#[path = "c19_mods/boundary_and_data_isolation.rs"]
mod boundary_and_data_isolation;
#[path = "c19_mods/fault_containment_and_lifecycle.rs"]
mod fault_containment_and_lifecycle;
