//! Global hotkeys, through the Carbon event manager: the one public way to
//! take a key system-wide that refuses a key another application already
//! holds, and that needs no permission beyond Accessibility.

use std::ffi::c_void;
use std::ptr::{self, NonNull};

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_core_foundation::{CFData, CFRetained, CFString, CFType};
use objc2_foundation::{
    NSDistributedNotificationCenter, NSNotification, NSObjectProtocol, NSOperationQueue, ns_string,
};
use paneleter_core::Hotkey;

use crate::{key_code, modifier_flags};

type OsStatus = i32;
type EventRef = *mut c_void;
type EventHandlerRef = *mut c_void;
type EventHotKeyRef = *mut c_void;
type EventTargetRef = *mut c_void;
type EventHandler = unsafe extern "C" fn(*mut c_void, EventRef, *mut c_void) -> OsStatus;

#[repr(C)]
struct EventTypeSpec {
    class: u32,
    kind: u32,
}

#[repr(C)]
#[derive(Default)]
struct EventHotKeyId {
    signature: u32,
    id: u32,
}

const NO_ERR: OsStatus = 0;
const EVENT_NOT_HANDLED: OsStatus = -9874;
const EVENT_HOT_KEY_EXISTS: OsStatus = -9878;
const EVENT_CLASS_KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
const EVENT_HOT_KEY_PRESSED: u32 = 5;
const PARAM_DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
const TYPE_EVENT_HOT_KEY_ID: u32 = u32::from_be_bytes(*b"hkid");
const SIGNATURE: u32 = u32::from_be_bytes(*b"pnlt");
/// Registers a key only when no other application has, so a key someone else
/// uses is reported instead of shared or silently shadowed.
const HOT_KEY_EXCLUSIVE: u32 = 1;
const KEY_ACTION_DOWN: u16 = 0;
/// The shift key, in the modifier state the keyboard layout data takes.
const SHIFT_STATE: u32 = 0x02;
const NO_DEAD_KEYS: u32 = 1;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> EventTargetRef;
    fn GetEventDispatcherTarget() -> EventTargetRef;
    fn InstallEventHandler(
        target: EventTargetRef,
        handler: EventHandler,
        count: usize,
        types: *const EventTypeSpec,
        user_data: *mut c_void,
        out: *mut EventHandlerRef,
    ) -> OsStatus;
    fn RemoveEventHandler(handler: EventHandlerRef) -> OsStatus;
    fn RegisterEventHotKey(
        code: u32,
        modifiers: u32,
        id: EventHotKeyId,
        target: EventTargetRef,
        options: u32,
        out: *mut EventHotKeyRef,
    ) -> OsStatus;
    fn UnregisterEventHotKey(hotkey: EventHotKeyRef) -> OsStatus;
    fn GetEventParameter(
        event: EventRef,
        name: u32,
        kind: u32,
        actual_kind: *mut u32,
        size: usize,
        actual_size: *mut usize,
        data: *mut c_void,
    ) -> OsStatus;
    fn TISCopyCurrentKeyboardLayoutInputSource() -> *const CFType;
    fn TISGetInputSourceProperty(source: *const CFType, key: &CFString) -> *const CFData;
    static kTISPropertyUnicodeKeyLayoutData: &'static CFString;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: *const c_void,
        code: u16,
        action: u16,
        modifiers: u32,
        keyboard: u32,
        options: u32,
        dead_keys: *mut u32,
        max: usize,
        length: *mut usize,
        text: *mut u16,
    ) -> OsStatus;
}

/// Why a hotkey was left unbound.
#[derive(Debug, thiserror::Error)]
pub enum HotkeyError {
    #[error("no key of the keyboard layout in use types it")]
    NoKey,
    #[error("the system or another application already holds it")]
    Taken,
    #[error("the system refused it ({0})")]
    Refused(i32),
    #[error("hotkeys cannot be taken in this session")]
    Unavailable,
}

struct Inner {
    on_press: Box<dyn FnMut(Hotkey)>,
    bound: Vec<Hotkey>,
}

/// The hotkeys bound system-wide, calling a handler on the main thread's
/// event loop when one is pressed, for as long as this is kept.
pub struct Hotkeys {
    inner: NonNull<Inner>,
    handler: EventHandlerRef,
    registered: Vec<EventHotKeyRef>,
}

impl Hotkeys {
    pub fn new(_mtm: MainThreadMarker, on_press: impl FnMut(Hotkey) + 'static) -> Option<Self> {
        let inner = NonNull::from(Box::leak(Box::new(Inner {
            on_press: Box::new(on_press),
            bound: Vec::new(),
        })));
        let spec = EventTypeSpec {
            class: EVENT_CLASS_KEYBOARD,
            kind: EVENT_HOT_KEY_PRESSED,
        };
        let mut handler = ptr::null_mut();
        let status = unsafe {
            InstallEventHandler(
                // The settings runtime consumes hotkeys at the application
                // target without checking their signature. Handle ours before
                // that target; `pressed` passes every other signature through.
                GetEventDispatcherTarget(),
                pressed,
                1,
                &spec,
                inner.as_ptr().cast(),
                &mut handler,
            )
        };
        if status != NO_ERR {
            // SAFETY: the system did not take the pointer.
            drop(unsafe { Box::from_raw(inner.as_ptr()) });
            return None;
        }
        Some(Hotkeys {
            inner,
            handler,
            registered: Vec::new(),
        })
    }

    /// Binds `hotkeys` in place of those bound before, and returns the ones
    /// left unbound with the reason. Letters and digits are found in the
    /// keyboard layout in use now.
    pub fn bind(
        &mut self,
        hotkeys: impl IntoIterator<Item = Hotkey>,
    ) -> Vec<(Hotkey, HotkeyError)> {
        self.unbind();
        let typed = typing();
        let mut bound = Vec::new();
        let mut rejected = Vec::new();
        for hotkey in hotkeys {
            let Some(code) = key_code(hotkey.key, &typed) else {
                rejected.push((hotkey, HotkeyError::NoKey));
                continue;
            };
            let id = EventHotKeyId {
                signature: SIGNATURE,
                id: u32::try_from(bound.len()).unwrap_or(u32::MAX),
            };
            let mut registered = ptr::null_mut();
            let status = unsafe {
                RegisterEventHotKey(
                    u32::from(code),
                    modifier_flags(&hotkey.modifiers),
                    id,
                    GetApplicationEventTarget(),
                    HOT_KEY_EXCLUSIVE,
                    &mut registered,
                )
            };
            match status {
                NO_ERR => {
                    self.registered.push(registered);
                    bound.push(hotkey);
                }
                EVENT_HOT_KEY_EXISTS => rejected.push((hotkey, HotkeyError::Taken)),
                code => rejected.push((hotkey, HotkeyError::Refused(code))),
            }
        }
        // SAFETY: the handler reads `bound` only while the event loop runs,
        // never during this call.
        unsafe { (*self.inner.as_ptr()).bound = bound };
        rejected
    }

    fn unbind(&mut self) {
        for hotkey in self.registered.drain(..) {
            unsafe { UnregisterEventHotKey(hotkey) };
        }
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        self.unbind();
        unsafe { RemoveEventHandler(self.handler) };
        // SAFETY: the handler that held the pointer is removed.
        drop(unsafe { Box::from_raw(self.inner.as_ptr()) });
    }
}

unsafe extern "C" fn pressed(_call: *mut c_void, event: EventRef, inner: *mut c_void) -> OsStatus {
    let mut id = EventHotKeyId::default();
    let status = unsafe {
        GetEventParameter(
            event,
            PARAM_DIRECT_OBJECT,
            TYPE_EVENT_HOT_KEY_ID,
            ptr::null_mut(),
            size_of::<EventHotKeyId>(),
            ptr::null_mut(),
            (&raw mut id).cast(),
        )
    };
    // Hotkeys registered by another part of the process go on to its own
    // handler.
    if status != NO_ERR || id.signature != SIGNATURE {
        return EVENT_NOT_HANDLED;
    }
    // SAFETY: `inner` is the pointer `Hotkeys::new` installed, alive until
    // the handler is removed.
    let inner = unsafe { &mut *inner.cast::<Inner>() };
    if let Some(hotkey) = usize::try_from(id.id)
        .ok()
        .and_then(|index| inner.bound.get(index))
        .cloned()
    {
        (inner.on_press)(hotkey);
    }
    NO_ERR
}

/// What each key types, with or without shift, in the keyboard layout in
/// use.
fn typing() -> impl Fn(u16, bool) -> Option<char> {
    let layout = unsafe {
        NonNull::new(TISCopyCurrentKeyboardLayoutInputSource().cast_mut())
            .map(|source| CFRetained::from_raw(source))
    }
    .and_then(|source| {
        let data = unsafe { TISGetInputSourceProperty(&*source, kTISPropertyUnicodeKeyLayoutData) };
        // SAFETY: the property is a CFData owned by the input source, which
        // the returned data keeps alive with it.
        NonNull::new(data.cast_mut()).map(|data| unsafe { CFRetained::retain(data) })
    });
    let keyboard = u32::from(unsafe { LMGetKbdType() });
    move |code, shifted| {
        let layout = layout.as_ref()?;
        let mut dead_keys = 0;
        let mut text = [0u16; 4];
        let mut length = 0;
        let status = unsafe {
            UCKeyTranslate(
                layout.byte_ptr().cast(),
                code,
                KEY_ACTION_DOWN,
                if shifted { SHIFT_STATE } else { 0 },
                keyboard,
                NO_DEAD_KEYS,
                &mut dead_keys,
                text.len(),
                &mut length,
                text.as_mut_ptr(),
            )
        };
        if status != NO_ERR || length != 1 {
            return None;
        }
        char::from_u32(u32::from(text[0])).map(|c| c.to_ascii_lowercase())
    }
}

/// Calls a handler on the main thread after the keyboard layout in use
/// changes, which moves the keys that type letters and digits, for as long
/// as this is kept.
pub struct KeyboardLayoutWatch {
    token: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

impl KeyboardLayoutWatch {
    pub fn new(_mtm: MainThreadMarker, handler: impl Fn() + 'static) -> Self {
        let block = RcBlock::new(move |_: NonNull<NSNotification>| handler());
        let token = unsafe {
            NSDistributedNotificationCenter::defaultCenter()
                .addObserverForName_object_queue_usingBlock(
                    Some(ns_string!(
                        "com.apple.Carbon.TISNotifySelectedKeyboardInputSourceChanged"
                    )),
                    None,
                    Some(&NSOperationQueue::mainQueue()),
                    &block,
                )
        };
        KeyboardLayoutWatch { token }
    }
}

impl Drop for KeyboardLayoutWatch {
    fn drop(&mut self) {
        unsafe {
            NSDistributedNotificationCenter::defaultCenter().removeObserver((*self.token).as_ref())
        };
    }
}
