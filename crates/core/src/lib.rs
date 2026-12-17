//! Platform-independent core of paneleter.
//!
//! Everything here is pure: it computes where windows go from the panel
//! definitions and what occupies them, and never talks to a window system.

mod command;
mod error;
mod geometry;
mod hotkey_file;
mod layout_file;
mod recovery;
mod rules;
mod state;

pub use error::*;
pub use geometry::*;
pub use hotkey_file::*;
pub use layout_file::*;
pub use recovery::*;
pub use state::*;

pub use rules::*;

mod daemon_config;
pub use daemon_config::*;

mod borders;
pub use borders::*;
mod overlay;
pub use overlay::*;
mod shape;
pub use shape::*;
