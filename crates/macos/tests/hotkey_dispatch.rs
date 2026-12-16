// Carbon event targets must be exercised on the process's main thread.
#[cfg(target_os = "macos")]
fn main() {
    macos::hotkeys_survive_a_later_application_handler();
}

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::Cell;
    use std::ffi::c_void;
    use std::ptr;
    use std::rc::Rc;

    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use paneleter_core::Hotkey;
    use paneleter_macos::Hotkeys;

    type EventRef = *mut c_void;
    type Target = *mut c_void;
    type Handler = *mut c_void;

    #[repr(C)]
    struct EventType {
        class: u32,
        kind: u32,
    }

    #[repr(C)]
    struct HotkeyId {
        signature: u32,
        id: u32,
    }

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn GetApplicationEventTarget() -> Target;
        fn GetEventDispatcherTarget() -> Target;
        fn InstallEventHandler(
            target: Target,
            handler: unsafe extern "C" fn(*mut c_void, EventRef, *mut c_void) -> i32,
            count: usize,
            types: *const EventType,
            context: *mut c_void,
            result: *mut Handler,
        ) -> i32;
        fn RemoveEventHandler(handler: Handler) -> i32;
        fn CreateEvent(
            allocator: *const c_void,
            class: u32,
            kind: u32,
            time: f64,
            attributes: u32,
            result: *mut EventRef,
        ) -> i32;
        fn SetEventParameter(
            event: EventRef,
            name: u32,
            kind: u32,
            size: usize,
            value: *const c_void,
        ) -> i32;
        fn SendEventToEventTarget(event: EventRef, target: Target) -> i32;
        fn ReleaseEvent(event: EventRef);
    }

    // The settings runtime installs this kind of handler after Paneleter's:
    // it accepts every hotkey, including another registrant's signature.
    unsafe extern "C" fn settings_handler(
        _: *mut c_void,
        _: EventRef,
        context: *mut c_void,
    ) -> i32 {
        let received = unsafe { &*context.cast::<Cell<usize>>() };
        received.set(received.get() + 1);
        0
    }

    unsafe fn send(signature: [u8; 4]) {
        let mut event = ptr::null_mut();
        let id = HotkeyId {
            signature: u32::from_be_bytes(signature),
            id: 0,
        };
        unsafe {
            assert_eq!(
                CreateEvent(
                    ptr::null(),
                    u32::from_be_bytes(*b"keyb"),
                    5,
                    0.,
                    0,
                    &mut event
                ),
                0
            );
            assert_eq!(
                SetEventParameter(
                    event,
                    u32::from_be_bytes(*b"----"),
                    u32::from_be_bytes(*b"hkid"),
                    size_of::<HotkeyId>(),
                    (&raw const id).cast()
                ),
                0
            );
            let target = GetApplicationEventTarget();
            assert_eq!(
                SetEventParameter(
                    event,
                    u32::from_be_bytes(*b"ptrg"),
                    u32::from_be_bytes(*b"etrg"),
                    size_of::<Target>(),
                    (&raw const target).cast()
                ),
                0
            );
            assert_eq!(SendEventToEventTarget(event, GetEventDispatcherTarget()), 0);
            ReleaseEvent(event);
        }
    }

    pub fn hotkeys_survive_a_later_application_handler() {
        let mtm = MainThreadMarker::new().expect("main thread");
        let _application = NSApplication::sharedApplication(mtm);
        let received = Rc::new(Cell::new(0));
        let count = Rc::clone(&received);
        let mut hotkeys = Hotkeys::new(mtm, move |_| count.set(count.get() + 1)).unwrap();
        let key: Hotkey = "ctrl-alt-shift-super-f19".parse().unwrap();
        assert!(hotkeys.bind([key]).is_empty());
        let settings_received = Cell::new(0usize);
        let spec = EventType {
            class: u32::from_be_bytes(*b"keyb"),
            kind: 5,
        };
        let mut handler = ptr::null_mut();
        unsafe {
            assert_eq!(
                InstallEventHandler(
                    GetApplicationEventTarget(),
                    settings_handler,
                    1,
                    &spec,
                    (&raw const settings_received).cast_mut().cast(),
                    &mut handler
                ),
                0
            );
            send(*b"pnlt");
            send(*b"test");
            RemoveEventHandler(handler);
        }
        assert_eq!(
            received.get(),
            1,
            "Paneleter's hotkey must reach its own callback"
        );
        assert_eq!(
            settings_received.get(),
            1,
            "unrelated hotkeys must still reach the settings runtime"
        );
        println!("hotkeys survive a later application handler; unrelated events pass through");
    }
}
