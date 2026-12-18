use objc2_app_kit::{NSApplicationActivationPolicy, NSWorkspace};

// objc2-application-services binds these calls but keeps
// `ProcessSerialNumber` private to the crate, so they cannot be called
// through it.
#[repr(C)]
#[derive(Default)]
struct ProcessSerialNumber {
    high: u32,
    low: u32,
}

const SET_FRONT_PROCESS_FRONT_WINDOW_ONLY: u32 = 1 << 0;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn GetProcessForPID(pid: i32, psn: *mut ProcessSerialNumber) -> i32;
    fn SetFrontProcessWithOptions(psn: *const ProcessSerialNumber, options: u32) -> i32;
}

/// An application that shows windows in the Dock and the app switcher.
#[derive(Debug, Clone)]
pub struct Application {
    pub pid: i32,
    pub name: String,
}

/// The running applications that have ordinary windows; agents and
/// background processes are left out.
pub fn applications() -> Vec<Application> {
    NSWorkspace::sharedWorkspace()
        .runningApplications()
        .iter()
        .filter(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular)
        .map(|app| Application {
            pid: app.processIdentifier(),
            name: app
                .localizedName()
                .map(|name| name.to_string())
                .unwrap_or_default(),
        })
        .collect()
}

/// Makes the application running as `pid` the active one, so the window it
/// raised receives the keyboard focus. Only that front window comes forward;
/// the application's other windows keep their place in the stacking order.
pub fn activate(pid: i32) {
    // `NSRunningApplication::activateWithOptions` brings every window of the
    // application forward, as the app switcher does, even without
    // `ActivateAllWindows`; only the deprecated Process Manager call has an
    // option that keeps it to the front window.
    let mut psn = ProcessSerialNumber::default();
    let found = unsafe { GetProcessForPID(pid, &mut psn) };
    if found != 0 {
        tracing::debug!(
            pid,
            status = found,
            "no process serial number for the application"
        );
        return;
    }
    let status = unsafe { SetFrontProcessWithOptions(&psn, SET_FRONT_PROCESS_FRONT_WINDOW_ONLY) };
    if status != 0 {
        tracing::debug!(
            pid,
            status,
            "the application could not be brought to the front"
        );
    }
}

/// The application that receives key events.
pub fn frontmost_application() -> Option<i32> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    Some(app.processIdentifier())
}
