use objc2_app_kit::{
    NSApplicationActivationOptions, NSApplicationActivationPolicy, NSRunningApplication,
    NSWorkspace,
};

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
/// raised receives the keyboard focus.
pub fn activate(pid: i32) {
    if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
        app.activateWithOptions(NSApplicationActivationOptions::empty());
    }
}

/// The application that receives key events.
pub fn frontmost_application() -> Option<i32> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    Some(app.processIdentifier())
}
