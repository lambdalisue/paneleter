use objc2_service_management::{SMAppService, SMAppServiceStatus};

/// Whether the running app opens at login: registered and not turned off in
/// System Settings.
pub fn opens_at_login() -> bool {
    // SAFETY: the main app service needs no arguments and is always present.
    unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled }
}

/// Registers or unregisters the running app as a login item. Only an app
/// bundle can be registered.
pub fn set_opens_at_login(open: bool) -> Result<(), String> {
    // SAFETY: as above; the calls report failure through the returned error.
    let service = unsafe { SMAppService::mainAppService() };
    let result = if open {
        unsafe { service.registerAndReturnError() }
    } else {
        unsafe { service.unregisterAndReturnError() }
    };
    result.map_err(|error| error.localizedDescription().to_string())
}
