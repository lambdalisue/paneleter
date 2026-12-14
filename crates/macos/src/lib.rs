//! The macOS layer of paneleter. It reads windows and displays and changes
//! window frames through the Accessibility API, which needs nothing more
//! than the Accessibility permission.

#[cfg(any(test, target_os = "macos"))]
mod frame_application;
#[cfg(any(test, target_os = "macos"))]
mod grab_target;
#[cfg(any(test, target_os = "macos"))]
mod hint_text;
#[cfg(any(test, target_os = "macos"))]
mod indicator_geometry;
mod key_codes;
mod own_frames;
#[cfg(any(test, target_os = "macos"))]
mod screen_frame;
mod space_key;

#[cfg(target_os = "macos")]
mod applications;
#[cfg(target_os = "macos")]
mod ax;
#[cfg(target_os = "macos")]
mod displays;
#[cfg(target_os = "macos")]
mod file_watch;
#[cfg(target_os = "macos")]
mod hotkeys;
#[cfg(target_os = "macos")]
mod indicators;
#[cfg(target_os = "macos")]
mod input;
#[cfg(target_os = "macos")]
mod login_item;
#[cfg(target_os = "macos")]
mod observer;
#[cfg(target_os = "macos")]
mod panel_overlay;
#[cfg(target_os = "macos")]
mod run_loop;
#[cfg(target_os = "macos")]
mod session;
#[cfg(target_os = "macos")]
mod spaces;
#[cfg(target_os = "macos")]
mod status_item;
#[cfg(target_os = "macos")]
mod window_decoration;
#[cfg(target_os = "macos")]
mod window_info;

#[cfg(target_os = "macos")]
pub use applications::*;
#[cfg(target_os = "macos")]
pub use ax::*;
#[cfg(target_os = "macos")]
pub use displays::*;
#[cfg(target_os = "macos")]
pub use file_watch::*;
#[cfg(target_os = "macos")]
pub use hotkeys::*;
#[cfg(target_os = "macos")]
pub use input::*;
pub use key_codes::*;
#[cfg(target_os = "macos")]
pub use login_item::*;
#[cfg(target_os = "macos")]
pub use observer::*;
pub use own_frames::*;
#[cfg(target_os = "macos")]
pub use run_loop::*;
#[cfg(target_os = "macos")]
pub use session::*;
pub use space_key::*;
#[cfg(target_os = "macos")]
pub use spaces::window_spaces;
#[cfg(target_os = "macos")]
pub use status_item::*;

#[cfg(target_os = "macos")]
mod server_border;
