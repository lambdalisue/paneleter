//! Each outline has its own ordering connection, independent of AppKit's group.
use crate::indicator_geometry::Outline;
use objc2::MainThreadMarker;
use objc2_core_foundation::{
    CFArray, CFNumber, CFRetained, CFType, CGAffineTransform, CGPoint, CGRect, CGSize,
};
use objc2_core_graphics::CGContext;
use std::ffi::{CStr, c_void};
use std::ptr::NonNull;
use std::sync::OnceLock;

type NewConnection = unsafe extern "C" fn(i32, *mut i32) -> i32;
type ReleaseConnection = unsafe extern "C" fn(i32) -> i32;
type Region = unsafe extern "C" fn(*const CGRect, *mut *const CFType) -> i32;
type NewWindow = unsafe extern "C" fn(i32, i32, f32, f32, *const CFType, *mut u32) -> i32;
type ReleaseWindow = unsafe extern "C" fn(i32, u32) -> i32;
type Shape = unsafe extern "C" fn(i32, u32, f32, f32, *const CFType) -> i32;
type Move = unsafe extern "C" fn(i32, u32, *const CGPoint) -> i32;
type Tags = unsafe extern "C" fn(i32, u32, *const u64, i32) -> i32;
type Opacity = unsafe extern "C" fn(i32, u32, bool) -> i32;
type Alpha = unsafe extern "C" fn(i32, u32, f32) -> i32;
type Level = unsafe extern "C" fn(i32, u32, i32) -> i32;
type Order = unsafe extern "C" fn(i32, u32, i32, u32) -> i32;
type Resolution = unsafe extern "C" fn(i32, u32, f64) -> i32;
type Context = unsafe extern "C" fn(i32, u32, *const CFType) -> *mut CGContext;
type Transaction = unsafe extern "C" fn(i32) -> *const CFType;
type TransactionLevel = unsafe extern "C" fn(*const CFType, u32, i32);
type TransactionMove = unsafe extern "C" fn(*const CFType, u32, CGPoint);
type TransactionTransform = unsafe extern "C" fn(*const CFType, u32, i32, i32, CGAffineTransform);
type Commit = unsafe extern "C" fn(*const CFType, i32);
type MoveToSpace = unsafe extern "C" fn(i32, *const CFArray, u64);
type FlushContent = unsafe extern "C" fn(i32, u32, *const CFType);
type Thaw = unsafe extern "C" fn(i32, u32);
type Shadow = unsafe extern "C" fn(i32, u32, f32, f32, i32, i32) -> i32;
struct Api {
    new_connection: NewConnection,
    release_connection: ReleaseConnection,
    region: Region,
    new_window: NewWindow,
    release_window: ReleaseWindow,
    shape: Shape,
    mov: Move,
    tags: Tags,
    opacity: Opacity,
    alpha: Alpha,
    level: Level,
    order: Order,
    resolution: Resolution,
    context: Context,
    shadow: Shadow,
    flush_content: FlushContent,
    thaw: Thaw,
    move_to_space: MoveToSpace,
    transaction: Transaction,
    transaction_level: TransactionLevel,
    commit: Commit,
    transaction_move: TransactionMove,
    transaction_transform: TransactionTransform,
}
fn lookup(name: &CStr) -> Option<*mut c_void> {
    // SAFETY: this only resolves symbols; their callers assign the known C ABI.
    NonNull::new(unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) }).map(NonNull::as_ptr)
}
fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| {
        macro_rules! load {
            ($name:expr,$ty:ty) => {
                std::mem::transmute::<*mut c_void, $ty>(lookup($name)?)
            };
        }
        // SAFETY: these signatures are the window-server C ABI. Missing APIs
        // disable outlines without affecting layout management.
        unsafe {
            Some(Api {
                new_connection: load!(c"SLSNewConnection", NewConnection),
                release_connection: load!(c"SLSReleaseConnection", ReleaseConnection),
                region: load!(c"CGSNewRegionWithRect", Region),
                new_window: load!(c"SLSNewWindow", NewWindow),
                release_window: load!(c"SLSReleaseWindow", ReleaseWindow),
                shape: load!(c"SLSSetWindowShape", Shape),
                mov: load!(c"SLSMoveWindow", Move),
                tags: load!(c"SLSSetWindowTags", Tags),
                opacity: load!(c"SLSSetWindowOpacity", Opacity),
                alpha: load!(c"SLSSetWindowAlpha", Alpha),
                level: load!(c"SLSSetWindowLevel", Level),
                order: load!(c"SLSOrderWindow", Order),
                resolution: load!(c"SLSSetWindowResolution", Resolution),
                context: load!(c"SLWindowContextCreate", Context),
                transaction: load!(c"SLSTransactionCreate", Transaction),
                transaction_level: load!(c"SLSTransactionSetWindowLevel", TransactionLevel),
                transaction_move: load!(c"SLSTransactionMoveWindowWithGroup", TransactionMove),
                transaction_transform: load!(
                    c"SLSTransactionSetWindowTransform",
                    TransactionTransform
                ),
                commit: load!(c"SLSTransactionCommit", Commit),
                move_to_space: load!(c"SLSMoveWindowsToManagedSpace", MoveToSpace),
                flush_content: load!(c"SLSFlushWindowContentRegion", FlushContent),
                thaw: load!(c"SLSWindowThaw", Thaw),
                shadow: load!(c"SLSSetWindowShadowParameters", Shadow),
            })
        }
    })
    .as_ref()
}
fn region(api: &Api, width: i32, height: i32) -> Option<CFRetained<CFType>> {
    let rect = CGRect::new(
        CGPoint::new(0., 0.),
        CGSize::new(width.into(), height.into()),
    );
    let mut result = std::ptr::null();
    // SAFETY: the region function transfers one CF reference on success.
    if unsafe { (api.region)(&rect, &mut result) } != 0 {
        return None;
    }
    NonNull::new(result.cast_mut()).map(|pointer| unsafe { CFRetained::from_raw(pointer) })
}

pub(crate) struct ServerBorder {
    api: &'static Api,
    connection: i32,
    window: u32,
    context: Option<CFRetained<CGContext>>,
    style: Option<Outline>,
    level: Option<i64>,
    scale: f64,
    space: Option<u64>,
    _thread: MainThreadMarker,
}
impl ServerBorder {
    pub(crate) fn new(mtm: MainThreadMarker, style: Outline, scale: f64) -> Option<Self> {
        let api = api()?;
        let mut connection = 0;
        // SAFETY: the connection and all its windows stay on the main thread.
        if unsafe { (api.new_connection)(0, &mut connection) } != 0 {
            return None;
        }
        let mut this = Self {
            api,
            connection,
            window: 0,
            context: None,
            style: None,
            level: None,
            scale,
            space: None,
            _thread: mtm,
        };
        let area = region(api, style.frame.w, style.frame.h)?;
        // SAFETY: all output pointers are initialized, and the region is live.
        unsafe {
            let tags = (1u64 << 1) | (1u64 << 9);
            if (api.new_window)(connection, 2, -9999., -9999., &*area, &mut this.window) != 0 {
                return None;
            }
            (api.tags)(connection, this.window, &tags, 64);
            (api.opacity)(connection, this.window, false);
            (api.alpha)(connection, this.window, 1.);
            (api.shadow)(connection, this.window, 0., 0., 0, 0);
            (api.resolution)(connection, this.window, scale);
            this.context = Some(CFRetained::from_raw(NonNull::new((api.context)(
                connection,
                this.window,
                std::ptr::null(),
            ))?));
        }
        Some(this)
    }
    pub(crate) fn number(&self) -> u32 {
        self.window
    }
    pub(crate) fn update(
        &mut self,
        style: Outline,
        level: i64,
        scale: f64,
        paint: impl FnOnce(&CGContext, Outline),
    ) {
        let recreate = self.style.is_some_and(|old| {
            crate::indicator_geometry::surface_size_changed(
                old.frame,
                style.frame,
                self.scale,
                scale,
            )
        });
        // SAFETY: this connection owns the window; no target window is changed.
        unsafe {
            if self.style.is_none_or(|old| old.frame != style.frame)
                && let Some(area) = region(self.api, style.frame.w, style.frame.h)
            {
                (self.api.shape)(
                    self.connection,
                    self.window,
                    style.frame.x as f32,
                    style.frame.y as f32,
                    &*area,
                );
                let position = CGPoint::new(style.frame.x.into(), style.frame.y.into());
                (self.api.mov)(self.connection, self.window, &position);
            }
            if self.level != Some(level) {
                (self.api.level)(self.connection, self.window, level as i32);
                self.level = Some(level);
            }
            if self.scale != scale {
                (self.api.resolution)(self.connection, self.window, scale);
                self.scale = scale;
                self.style = None;
            }
        }
        if recreate {
            // A new context resets the backing bounds after resizing or moving
            // between display scales. Reusing the old clip can truncate edges.
            let pointer =
                unsafe { (self.api.context)(self.connection, self.window, std::ptr::null()) };
            let Some(pointer) = NonNull::new(pointer) else {
                return;
            };
            self.context = Some(unsafe { CFRetained::from_raw(pointer) });
            self.style = None;
        }
        if self.style != Some(style) {
            if let Some(context) = &self.context {
                paint(context, style);
                CGContext::flush(Some(context));
                // Publishing the context alone does not publish its backing surface.
                unsafe {
                    (self.api.flush_content)(self.connection, self.window, std::ptr::null());
                    (self.api.thaw)(self.connection, self.window);
                }
            }
            self.style = Some(style);
        }
    }
    pub(crate) fn order_behind(&mut self, target: u32) {
        if let Some(space) =
            crate::spaces::spaces_for_number(target).and_then(|spaces| spaces.first().copied())
            && self.space != Some(space)
        {
            let ids = CFArray::from_retained_objects(&[CFNumber::new_i64(self.window.into())]);
            // SAFETY: only our outline is assigned to the target's existing Space.
            unsafe {
                (self.api.move_to_space)(self.connection, ids.as_opaque(), space);
            }
            self.space = Some(space);
        }
        // SAFETY: the transaction owns no target resources; only our outline
        // is updated. Its creating connection must commit its own ordering.
        unsafe {
            if let Some(pointer) = NonNull::new((self.api.transaction)(self.connection).cast_mut())
            {
                let transaction = CFRetained::from_raw(pointer);
                (self.api.transaction_level)(
                    &*transaction,
                    self.window,
                    self.level.unwrap_or(0) as i32,
                );
                if let Some(style) = self.style {
                    let origin = CGPoint::new(style.frame.x.into(), style.frame.y.into());
                    (self.api.transaction_move)(&*transaction, self.window, origin);
                    let transform = CGAffineTransform {
                        a: 1.,
                        b: 0.,
                        c: 0.,
                        d: 1.,
                        tx: -origin.x,
                        ty: -origin.y,
                    };
                    (self.api.transaction_transform)(&*transaction, self.window, 0, 0, transform);
                }
                (self.api.commit)(&*transaction, 0);
            }
            // AppKit does not own this surface. Order it directly after the
            // geometry transaction, so it stays immediately behind its target.
            let result = (self.api.order)(self.connection, self.window, -1, target);
            if result != 0 {
                tracing::debug!(result, target, "could not order placement outline");
            }
        }
    }
}
impl Drop for ServerBorder {
    fn drop(&mut self) {
        // SAFETY: resources are released once on their creating main thread.
        unsafe {
            self.context.take();
            if self.window != 0 {
                (self.api.order)(self.connection, self.window, 0, 0);
                (self.api.release_window)(self.connection, self.window);
            }
            (self.api.release_connection)(self.connection);
        }
    }
}
