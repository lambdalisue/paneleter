//! The macOS layer of paneleter. It reads windows and displays and changes
//! window frames through the Accessibility API, which needs nothing more
//! than the Accessibility permission.

mod own_frames;

#[cfg(target_os = "macos")]
mod applications;
#[cfg(target_os = "macos")]
mod ax;
#[cfg(target_os = "macos")]
mod displays;
#[cfg(target_os = "macos")]
mod observer;
#[cfg(target_os = "macos")]
mod run_loop;
#[cfg(target_os = "macos")]
mod session;

#[cfg(target_os = "macos")]
pub use applications::*;
#[cfg(target_os = "macos")]
pub use ax::*;
#[cfg(target_os = "macos")]
pub use displays::*;
#[cfg(target_os = "macos")]
pub use observer::*;
pub use own_frames::*;
#[cfg(target_os = "macos")]
pub use run_loop::*;
#[cfg(target_os = "macos")]
pub use session::*;
