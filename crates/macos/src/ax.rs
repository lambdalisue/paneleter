use std::ffi::c_void;
use std::ptr::NonNull;

use objc2_application_services::{
    AXError, AXIsProcessTrustedWithOptions, AXUIElement, AXValue, AXValueType,
    kAXTrustedCheckOptionPrompt,
};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFRetained, CFString, CFType, CGPoint, CGSize,
};
use paneleter_core::Rect;

/// Whether this process holds the Accessibility permission. With `prompt`,
/// the system asks the user to grant it when it does not.
pub fn is_trusted(prompt: bool) -> bool {
    let key: &CFType = unsafe { kAXTrustedCheckOptionPrompt }.as_ref();
    let value: &CFType = CFBoolean::new(prompt).as_ref();
    let options = CFDictionary::<CFType, CFType>::from_slices(&[key], &[value]);
    unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) }
}

/// A window as the Accessibility API exposes it.
#[derive(Debug, Clone)]
pub struct Window {
    element: CFRetained<AXUIElement>,
    pid: i32,
}

impl PartialEq for Window {
    /// The same window, even when reached through two different element
    /// references.
    fn eq(&self, other: &Self) -> bool {
        *self.element == *other.element
    }
}

impl Window {
    pub(crate) fn new(element: CFRetained<AXUIElement>, pid: i32) -> Self {
        Window { element, pid }
    }

    pub(crate) fn element(&self) -> &AXUIElement {
        &self.element
    }

    /// The process the window belongs to.
    pub fn pid(&self) -> i32 {
        self.pid
    }

    pub fn title(&self) -> Option<String> {
        string(&self.element, "AXTitle")
    }

    /// Whether this is an ordinary document or application window, rather
    /// than a panel, sheet, dialog or other window paneleter should not
    /// place.
    pub fn is_standard(&self) -> bool {
        self.is_window()
            && string(&self.element, "AXSubrole").as_deref() == Some("AXStandardWindow")
    }

    /// Whether the element is a window at all, rather than the application
    /// or another element that a notification may name in its place.
    pub fn is_window(&self) -> bool {
        string(&self.element, "AXRole").as_deref() == Some("AXWindow")
    }

    /// The frame in global coordinates: the origin is the top-left corner of
    /// the main display and `y` grows downward.
    pub fn frame(&self) -> Option<Rect> {
        let position: CGPoint = value(&self.element, "AXPosition", AXValueType::CGPoint)?;
        let size: CGSize = value(&self.element, "AXSize", AXValueType::CGSize)?;
        Some(Rect {
            x: position.x.round() as i32,
            y: position.y.round() as i32,
            w: size.width.round() as i32,
            h: size.height.round() as i32,
        })
    }

    /// Observe rule attributes without rounding the native frame first.
    pub(crate) fn rule_attributes(&self) -> paneleter_core::Attributes {
        use paneleter_core::{AttributeValue, Attributes};
        let mut attributes = Attributes::new();
        if let Some(position) = value::<CGPoint>(&self.element, "AXPosition", AXValueType::CGPoint)
        {
            attributes.insert("position.x".into(), AttributeValue::Number(position.x));
            attributes.insert("position.y".into(), AttributeValue::Number(position.y));
        }
        if let Some(size) = value::<CGSize>(&self.element, "AXSize", AXValueType::CGSize) {
            attributes.insert("size.width".into(), AttributeValue::Number(size.width));
            attributes.insert("size.height".into(), AttributeValue::Number(size.height));
        }
        for (field, name) in [
            ("title", "AXTitle"),
            ("metadata.macos.role", "AXRole"),
            ("metadata.macos.subrole", "AXSubrole"),
        ] {
            if let Some(value) = string(&self.element, name) {
                attributes.insert(field.into(), AttributeValue::String(value));
            }
        }
        if let Ok(value) = attribute(&self.element, "AXMinimized")
            && let Ok(value) = value.downcast::<CFBoolean>()
        {
            attributes.insert(
                "metadata.macos.minimized".into(),
                AttributeValue::Bool(value.value()),
            );
        }
        attributes
    }

    /// Moves and resizes the window, and returns the frame it has
    /// afterwards, which the application may have adjusted.
    pub fn set_frame(&self, frame: Rect) -> Option<Rect> {
        // A cascade reorder only shifts windows of the same size; the resize
        // round trips and the enhanced UI toggle would make every stack switch
        // wait on each application for nothing.
        if !crate::frame_application::needs_resize(self.frame(), frame) {
            return self.move_to(frame.x, frame.y);
        }
        let application = unsafe { AXUIElement::new_application(self.pid) };
        let enhanced = attribute(&application, "AXEnhancedUserInterface")
            .ok()
            .and_then(|value| value.downcast::<CFBoolean>().ok())
            .is_some_and(|value| value.value());
        // Enhanced accessibility can animate frame changes, leaving successive
        // position and size writes out of sync. Restore the app's original mode
        // after this operation rather than changing its accessibility policy.
        crate::frame_application::without_enhanced_ui(
            enhanced,
            |enabled| {
                tracing::debug!(
                    pid = self.pid,
                    enabled,
                    "setting enhanced UI during frame application"
                );
                let name = CFString::from_static_str("AXEnhancedUserInterface");
                let value: &CFType = CFBoolean::new(enabled).as_ref();
                let code = unsafe { application.set_attribute_value(&name, value) };
                if code != AXError::Success {
                    tracing::warn!(
                        pid = self.pid,
                        code = code.0,
                        "could not change enhanced UI during frame application"
                    );
                }
            },
            || self.apply_frame(frame),
        )
    }

    /// Moves the window without resizing it, and returns the frame it has
    /// afterwards.
    pub fn move_to(&self, x: i32, y: i32) -> Option<Rect> {
        set_value(
            &self.element,
            "AXPosition",
            AXValueType::CGPoint,
            CGPoint::new(f64::from(x), f64::from(y)),
        );
        self.frame()
    }

    fn apply_frame(&self, frame: Rect) -> Option<Rect> {
        crate::frame_application::apply_frame(
            frame,
            |property, frame| match property {
                crate::frame_application::Property::Size => set_value(
                    &self.element,
                    "AXSize",
                    AXValueType::CGSize,
                    CGSize::new(f64::from(frame.w), f64::from(frame.h)),
                ),
                crate::frame_application::Property::Position => set_value(
                    &self.element,
                    "AXPosition",
                    AXValueType::CGPoint,
                    CGPoint::new(f64::from(frame.x), f64::from(frame.y)),
                ),
            },
            || self.frame(),
        )
    }

    /// Brings the window to the front of its application and makes it the
    /// main window. Activating the application is left to the caller.
    pub fn raise(&self) {
        let action = CFString::from_static_str("AXRaise");
        unsafe { self.element.perform_action(&action) };
        let main: &CFType = CFBoolean::new(true).as_ref();
        let name = CFString::from_static_str("AXMain");
        unsafe { self.element.set_attribute_value(&name, main) };
    }
}

/// The windows of the application running as `pid`, in the order the
/// application lists them.
pub fn application_windows(pid: i32) -> Vec<Window> {
    let application = unsafe { AXUIElement::new_application(pid) };
    let Ok(windows) = attribute(&application, "AXWindows") else {
        return Vec::new();
    };
    let Ok(windows) = windows.downcast::<CFArray>() else {
        return Vec::new();
    };
    // SAFETY: every element of an array an attribute returns is a CF object.
    let windows: CFRetained<CFArray<CFType>> = unsafe { CFRetained::cast_unchecked(windows) };
    windows
        .into_iter()
        .filter_map(|window| window.downcast::<AXUIElement>().ok())
        .map(|element| Window { element, pid })
        .collect()
}

/// The window of the application running as `pid` that has the keyboard
/// focus within it. The system-wide focused application is not asked for:
/// that request often fails with `kAXErrorCannotComplete`, so the caller
/// names the application, such as the frontmost one AppKit reports.
pub fn focused_window(pid: i32) -> Result<Window, AxError> {
    let application = unsafe { AXUIElement::new_application(pid) };
    let element = element(&application, "AXFocusedWindow")?;
    Ok(Window { element, pid })
}

/// [`focused_window`], giving up after `seconds` with `kAXErrorCannotComplete`
/// instead of waiting out the system's timeout, so an application that does
/// not answer stalls the caller only that long.
pub fn focused_window_within(pid: i32, seconds: f32) -> Result<Window, AxError> {
    let application = unsafe { AXUIElement::new_application(pid) };
    unsafe { application.set_messaging_timeout(seconds) };
    let element = element(&application, "AXFocusedWindow")?;
    Ok(Window { element, pid })
}

/// Why the Accessibility API refused a request: the attribute asked for and
/// the `AXError` code it answered with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("reading `{attribute}` failed with AXError {code}")]
pub struct AxError {
    pub attribute: &'static str,
    pub code: i32,
}

impl AxError {
    /// Whether the attribute has no value, rather than the read failing.
    pub fn is_no_value(&self) -> bool {
        self.code == AXError::NoValue.0
    }
}

fn element(element: &AXUIElement, name: &'static str) -> Result<CFRetained<AXUIElement>, AxError> {
    attribute(element, name)?
        .downcast::<AXUIElement>()
        .map_err(|_| AxError {
            attribute: name,
            code: AXError::IllegalArgument.0,
        })
}

fn attribute(element: &AXUIElement, name: &'static str) -> Result<CFRetained<CFType>, AxError> {
    let fail = |code: AXError| AxError {
        attribute: name,
        code: code.0,
    };
    let mut value: *const CFType = std::ptr::null();
    let attribute = CFString::from_static_str(name);
    let code = unsafe { element.copy_attribute_value(&attribute, NonNull::from(&mut value)) };
    if code != AXError::Success {
        return Err(fail(code));
    }
    // SAFETY: a successful copy hands over one reference to the value.
    NonNull::new(value.cast_mut())
        .map(|value| unsafe { CFRetained::from_raw(value) })
        .ok_or(fail(AXError::NoValue))
}

fn string(element: &AXUIElement, name: &'static str) -> Option<String> {
    Some(
        attribute(element, name)
            .ok()?
            .downcast::<CFString>()
            .ok()?
            .to_string(),
    )
}

/// An attribute holding a structure of `kind`, such as a point or a size.
fn value<T: Default>(element: &AXUIElement, name: &'static str, kind: AXValueType) -> Option<T> {
    let value = attribute(element, name).ok()?.downcast::<AXValue>().ok()?;
    let mut out = T::default();
    let ok = unsafe { value.value(kind, NonNull::from(&mut out).cast::<c_void>()) };
    ok.then_some(out)
}

fn set_value<T>(element: &AXUIElement, name: &'static str, kind: AXValueType, mut value: T) {
    let Some(value) = (unsafe { AXValue::new(kind, NonNull::from(&mut value).cast::<c_void>()) })
    else {
        return;
    };
    let name = CFString::from_static_str(name);
    let value: &CFType = value.as_ref();
    let code = unsafe { element.set_attribute_value(&name, value) };
    if code != AXError::Success {
        tracing::warn!(attribute = %name, code = code.0, "the window refused an attribute change");
    }
}
