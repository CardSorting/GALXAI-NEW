// [LAYER: PLUMBING]
//! Pure, stateless utilities, poison-resilient synchronization primitives, cryptographic helpers,
//! and Joy-Zoning v10 architectural boundary linters.
//!
//! Plumbing modules have zero dependencies on Domain, Core, Infrastructure, or UI layers.

pub mod crypto;
pub mod html;
pub mod joy_zoning;
pub mod prng;
pub mod qr;
pub mod sync;

pub use self::crypto::*;
pub use self::html::*;
pub use self::joy_zoning::*;
pub use self::prng::*;
pub use self::qr::*;
pub use self::sync::*;
