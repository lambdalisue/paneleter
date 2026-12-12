//! Platform-independent core of paneleter.
//!
//! Everything here is pure: it computes where windows go from the panel
//! definitions and what occupies them, and never talks to a window system.

mod config;
mod geometry;
mod state;

pub use config::*;
pub use geometry::*;
pub use state::*;
