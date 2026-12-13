//! Which Space a display shows and which Space a window is on.
//!
//! macOS has no public way to tell, so this reads it through private
//! functions of the window server, as `docs/adr` records. They are looked up
//! when first needed rather than linked, so a macOS without them still runs
//! paneleter, each display then counting as one Space.

use std::collections::BTreeMap;
use std::ffi::{CStr, c_void};
use std::ptr::NonNull;
use std::sync::OnceLock;

use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{
    CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CFUUID,
};
use objc2_core_graphics::CGDirectDisplayID;

use crate::Window;

type Connection = i32;

/// Every kind of Space a window may be on: the user's, full screen ones and
/// the system's.
const ALL_SPACES: i32 = 7;

struct Private {
    main_connection: unsafe extern "C" fn() -> Connection,
    copy_managed_display_spaces: unsafe extern "C" fn(Connection) -> *const CFArray,
    copy_spaces_for_windows:
        unsafe extern "C" fn(Connection, i32, *const CFArray) -> *const CFArray,
    window_of: unsafe extern "C" fn(*const AXUIElement, *mut u32) -> AXError,
    display_uuid: unsafe extern "C" fn(CGDirectDisplayID) -> *const CFUUID,
}

fn private() -> Option<&'static Private> {
    static PRIVATE: OnceLock<Option<Private>> = OnceLock::new();
    PRIVATE
        .get_or_init(|| {
            // SAFETY: each symbol, when present, has the signature given to it
            // here, as every tool that reads Spaces relies on.
            unsafe {
                Some(Private {
                    main_connection: std::mem::transmute::<
                        *mut c_void,
                        unsafe extern "C" fn() -> Connection,
                    >(symbol(c"CGSMainConnectionID")?),
                    copy_managed_display_spaces: std::mem::transmute::<
                        *mut c_void,
                        unsafe extern "C" fn(Connection) -> *const CFArray,
                    >(symbol(
                        c"CGSCopyManagedDisplaySpaces",
                    )?),
                    copy_spaces_for_windows: std::mem::transmute::<
                        *mut c_void,
                        unsafe extern "C" fn(Connection, i32, *const CFArray) -> *const CFArray,
                    >(symbol(
                        c"CGSCopySpacesForWindows",
                    )?),
                    window_of: std::mem::transmute::<
                        *mut c_void,
                        unsafe extern "C" fn(*const AXUIElement, *mut u32) -> AXError,
                    >(symbol(c"_AXUIElementGetWindow")?),
                    display_uuid: std::mem::transmute::<
                        *mut c_void,
                        unsafe extern "C" fn(CGDirectDisplayID) -> *const CFUUID,
                    >(symbol(
                        c"CGDisplayCreateUUIDFromDisplayID",
                    )?),
                })
            }
        })
        .as_ref()
}

fn symbol(name: &CStr) -> Option<*mut c_void> {
    let found = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
    if found.is_null() {
        tracing::debug!(
            ?name,
            "a private function is missing; Spaces are not told apart"
        );
        None
    } else {
        Some(found)
    }
}

/// Takes over the one reference a `Copy` or `Create` function returned.
///
/// # Safety
///
/// `raw` must be null or such a reference to a `T`.
unsafe fn owned<T: objc2_core_foundation::Type>(raw: *const T) -> Option<CFRetained<T>> {
    NonNull::new(raw.cast_mut()).map(|raw| unsafe { CFRetained::from_raw(raw) })
}

/// The Space each of `displays` shows, for those whose Space could be read.
pub(crate) fn shown_spaces(displays: &[CGDirectDisplayID]) -> BTreeMap<CGDirectDisplayID, u64> {
    let Some(private) = private() else {
        return BTreeMap::new();
    };
    let connection = unsafe { (private.main_connection)() };
    let Some(entries) = (unsafe { owned((private.copy_managed_display_spaces)(connection)) })
    else {
        return BTreeMap::new();
    };
    // SAFETY: the window server lists one dictionary per display.
    let entries: CFRetained<CFArray<CFType>> = unsafe { CFRetained::cast_unchecked(entries) };
    let by_display: BTreeMap<String, u64> = entries
        .into_iter()
        .filter_map(|entry| {
            let entry = dictionary(entry)?;
            let display = entry
                .get(&CFString::from_static_str("Display Identifier"))?
                .downcast::<CFString>()
                .ok()?
                .to_string();
            let current = dictionary(entry.get(&CFString::from_static_str("Current Space"))?)?;
            Some((display, number(&current, "ManagedSpaceID")?))
        })
        .collect();
    displays
        .iter()
        .filter_map(|&display| {
            let uuid = unsafe { owned((private.display_uuid)(display)) }
                .and_then(|uuid| CFUUID::new_string(None, Some(&uuid)))
                .map(|uuid| uuid.to_string());
            // With "Displays have separate Spaces" turned off, one entry
            // called "Main" covers every display.
            let space = uuid
                .and_then(|uuid| by_display.get(&uuid))
                .or_else(|| by_display.get("Main"))?;
            Some((display, *space))
        })
        .collect()
}

/// The Spaces `window` is on: several for a window shown on every Space,
/// `None` when they cannot be read.
pub(crate) fn window_number(window: &Window) -> Option<u32> {
    let private = private()?;
    let mut id = 0;
    let code = unsafe { (private.window_of)(window.element(), &mut id) };
    (code == AXError::Success).then_some(id)
}

pub fn window_spaces(window: &Window) -> Option<Vec<u64>> {
    spaces_for_number(window_number(window)?)
}

pub(crate) fn spaces_for_number(id: u32) -> Option<Vec<u64>> {
    let private = private()?;
    let ids = CFArray::from_retained_objects(&[CFNumber::new_i64(id.into())]);
    let connection = unsafe { (private.main_connection)() };
    let spaces = unsafe {
        owned((private.copy_spaces_for_windows)(
            connection,
            ALL_SPACES,
            (*ids).as_opaque(),
        ))
    }?;
    // SAFETY: the window server answers with an array of numbers.
    let spaces: CFRetained<CFArray<CFType>> = unsafe { CFRetained::cast_unchecked(spaces) };
    Some(
        spaces
            .into_iter()
            .filter_map(|space| u64::try_from(space.downcast::<CFNumber>().ok()?.as_i64()?).ok())
            .collect(),
    )
}

fn dictionary(value: CFRetained<CFType>) -> Option<CFRetained<CFDictionary<CFString, CFType>>> {
    let value = value.downcast::<CFDictionary>().ok()?;
    // SAFETY: the window server keys its dictionaries by string.
    Some(unsafe { CFRetained::cast_unchecked(value) })
}

fn number(dictionary: &CFDictionary<CFString, CFType>, key: &'static str) -> Option<u64> {
    let value = dictionary
        .get(&CFString::from_static_str(key))?
        .downcast::<CFNumber>()
        .ok()?;
    u64::try_from(value.as_i64()?).ok()
}

/// Stable display UUID, when the system provides it.
pub(crate) fn display_identifier(display: CGDirectDisplayID) -> Option<String> {
    let private = private()?;
    // SAFETY: the create function transfers one reference to a CFUUID.
    let uuid = unsafe { owned((private.display_uuid)(display)) }?;
    CFUUID::new_string(None, Some(&uuid)).map(|value| value.to_string())
}
