//! Platform-independent core of paneleter.
//!
//! Everything here is pure: it computes where windows go from the panel
//! definitions and what occupies them, and never talks to a window system.

mod error;
mod geometry;
mod layout_file;
mod state;

pub use error::*;
pub use geometry::*;
pub use layout_file::*;
pub use state::*;
