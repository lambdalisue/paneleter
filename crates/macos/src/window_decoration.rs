//! Window-server decoration metadata and ordering of paneleter's own overlays.

use std::ffi::{CStr, c_void};
use std::ptr::NonNull;
use std::sync::OnceLock;

use objc2_core_foundation::{CFArray, CFNumber, CFRetained, CFType};

type MainConnection = unsafe extern "C" fn() -> i32;
type CreateTransaction = unsafe extern "C" fn(i32) -> *const CFType;
type OrderWindow = unsafe extern "C" fn(*const CFType, u32, i32, u32) -> i32;
type CommitTransaction = unsafe extern "C" fn(*const CFType, i32) -> i32;
type GetSublevel = unsafe extern "C" fn(i32, u32) -> i32;
type SetSublevel = unsafe extern "C" fn(*const CFType, u32, i32) -> i32;
type QueryWindows = unsafe extern "C" fn(i32, *const CFArray, u32) -> *const CFType;
type CopyWindows = unsafe extern "C" fn(*const CFType) -> *const CFType;
type Advance = unsafe extern "C" fn(*const CFType) -> bool;
type CopyRadii = unsafe extern "C" fn(*const CFType) -> *const CFArray;

struct Native {
    connection: MainConnection,
    ordering: Option<Ordering>,
    radii: Option<Radii>,
}

struct Ordering {
    create: CreateTransaction,
    order: OrderWindow,
    commit: CommitTransaction,
    get_sublevel: GetSublevel,
    set_sublevel: SetSublevel,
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
                    ordering: (|| {
                        Some(Ordering {
                            create: std::mem::transmute::<*mut c_void, CreateTransaction>(symbol(
                                c"SLSTransactionCreate",
                            )?),
                            order: std::mem::transmute::<*mut c_void, OrderWindow>(symbol(
                                c"SLSTransactionOrderWindow",
                            )?),
                            commit: std::mem::transmute::<*mut c_void, CommitTransaction>(symbol(
                                c"SLSTransactionCommit",
                            )?),
                            get_sublevel: std::mem::transmute::<*mut c_void, GetSublevel>(symbol(
                                c"SLSGetWindowSubLevel",
                            )?),
                            set_sublevel: std::mem::transmute::<*mut c_void, SetSublevel>(symbol(
                                c"SLSTransactionSetWindowSubLevel",
                            )?),
                        })
                    })(),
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

/// Orders only our overlay, without AppKit's application-group ordering.
pub(crate) fn order_above(overlay: u32, target: u32) -> bool {
    let Some(native) = native() else { return false };
    let Some(ordering) = &native.ordering else {
        return false;
    };
    // SAFETY: the connection function has no arguments and returns our connection.
    ordering.submit(unsafe { (native.connection)() }, overlay, target)
}

impl Ordering {
    fn submit(&self, connection: i32, overlay: u32, target: u32) -> bool {
        // SAFETY: IDs name existing server windows. The transaction changes only
        // our overlay, copying the target's sublevel before ordering above it.
        unsafe {
            let Some(transaction) = NonNull::new((self.create)(connection).cast_mut()) else {
                return false;
            };
            let transaction = CFRetained::from_raw(transaction);
            let sublevel = (self.get_sublevel)(connection, target);
            // These private commands do not provide reliable CGError results.
            // Treating their return registers as status re-enters AppKit's
            // application ordering and hides inactive borders again.
            (self.set_sublevel)(&*transaction, overlay, sublevel);
            (self.order)(&*transaction, overlay, 1, target);
            (self.commit)(&*transaction, 0);
        }
        true
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" fn create(_: i32) -> *const CFType {
        CFRetained::into_raw(CFNumber::new_i64(1))
            .cast::<CFType>()
            .as_ptr()
    }
    unsafe extern "C" fn unavailable(_: i32) -> *const CFType {
        std::ptr::null()
    }
    unsafe extern "C" fn sublevel(_: i32, _: u32) -> i32 {
        0
    }
    unsafe extern "C" fn set(_: *const CFType, _: u32, _: i32) -> i32 {
        123456
    }
    unsafe extern "C" fn order(_: *const CFType, _: u32, _: i32, _: u32) -> i32 {
        234567
    }
    unsafe extern "C" fn commit(_: *const CFType, _: i32) -> i32 {
        345678
    }

    fn ordering(create: CreateTransaction) -> Ordering {
        Ordering {
            create,
            get_sublevel: sublevel,
            set_sublevel: set,
            order,
            commit,
        }
    }

    #[test]
    fn submitted_commands_do_not_trigger_appkit_fallback_from_return_registers() {
        assert!(ordering(create).submit(1, 10, 20));
    }

    #[test]
    fn an_unavailable_transaction_uses_the_fallback() {
        assert!(!ordering(unavailable).submit(1, 10, 20));
    }
}
