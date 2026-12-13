//! Window-server decoration metadata for placement outlines.

use std::ffi::{CStr, c_void};
use std::ptr::NonNull;
use std::sync::OnceLock;

use objc2_core_foundation::{CFArray, CFNumber, CFRetained, CFType};

type MainConnection = unsafe extern "C" fn() -> i32;
type QueryWindows = unsafe extern "C" fn(i32, *const CFArray, u32) -> *const CFType;
type CopyWindows = unsafe extern "C" fn(*const CFType) -> *const CFType;
type Advance = unsafe extern "C" fn(*const CFType) -> bool;
type CopyRadii = unsafe extern "C" fn(*const CFType) -> *const CFArray;

struct Native {
    connection: MainConnection,
    radii: Option<Radii>,
}

struct Radii {
    query: QueryWindows,
    copy: CopyWindows,
    advance: Advance,
    radii: CopyRadii,
}

fn symbol(name: &CStr) -> Option<*mut c_void> {
    // SAFETY: the loader only looks up a symbol; callers assign its ABI.
    NonNull::new(unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) }).map(NonNull::as_ptr)
}

fn native() -> Option<&'static Native> {
    static NATIVE: OnceLock<Option<Native>> = OnceLock::new();
    NATIVE
        .get_or_init(|| {
            // SAFETY: these are the window-server C signatures. Missing symbols
            // disable each capability independently, without linking to private APIs.
            unsafe {
                Some(Native {
                    connection: std::mem::transmute::<*mut c_void, MainConnection>(symbol(
                        c"CGSMainConnectionID",
                    )?),
                    radii: (|| {
                        Some(Radii {
                            query: std::mem::transmute::<*mut c_void, QueryWindows>(symbol(
                                c"SLSWindowQueryWindows",
                            )?),
                            copy: std::mem::transmute::<*mut c_void, CopyWindows>(symbol(
                                c"SLSWindowQueryResultCopyWindows",
                            )?),
                            advance: std::mem::transmute::<*mut c_void, Advance>(symbol(
                                c"SLSWindowIteratorAdvance",
                            )?),
                            radii: std::mem::transmute::<*mut c_void, CopyRadii>(symbol(
                                c"SLSWindowIteratorGetCornerRadii",
                            )?),
                        })
                    })(),
                })
            }
        })
        .as_ref()
}

pub(crate) fn corner_radius(window: u32) -> Option<f64> {
    let native = native()?;
    let radii = native.radii.as_ref()?;
    let windows = CFArray::from_retained_objects(&[CFNumber::new_i64(window.into())]);
    // SAFETY: query/copy return owned CF objects; each is released by CFRetained.
    unsafe {
        let query = CFRetained::from_raw(NonNull::new(
            (radii.query)((native.connection)(), windows.as_opaque(), 0).cast_mut(),
        )?);
        let iterator = CFRetained::from_raw(NonNull::new((radii.copy)(&*query).cast_mut())?);
        if !(radii.advance)(&*iterator) {
            return None;
        }
        let values = CFRetained::from_raw(NonNull::new((radii.radii)(&*iterator).cast_mut())?);
        let values: CFRetained<CFArray<CFType>> = CFRetained::cast_unchecked(values);
        let radius = values.get(0)?.downcast::<CFNumber>().ok()?.as_f64()?;
        (radius.is_finite() && radius > 0.).then_some(radius)
    }
}
