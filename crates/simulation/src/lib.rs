//! Shared authoritative gameplay without desktop plugins or network credentials.
// Desktop-only helpers on shared types are intentionally unused here.
#![allow(dead_code, unused_imports)]
include!("modules.rs");
pub use authority::operator::{Adjustment, Operations, Rules, adjust_saved};
pub use authority::{LineReserve, SimulationHost};
