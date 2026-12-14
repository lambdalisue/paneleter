//! The settings window of paneleter, and the edits it makes to the files a
//! person can also write by hand.

mod files;
mod host;
mod recording;
#[cfg(target_os = "macos")]
mod window;

pub use files::*;
pub use host::*;
pub use recording::*;
#[cfg(target_os = "macos")]
pub use window::*;
