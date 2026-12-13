use std::cell::Cell;
use std::collections::BTreeMap;
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSBezierPath, NSColor,
    NSFont, NSPanel, NSTextAlignment, NSTextField, NSView, NSWindowAnimationBehavior,
    NSWindowCollectionBehavior, NSWindowOrderingMode, NSWindowStyleMask,
};
use objc2_core_graphics::{CGDisplayBounds, CGMainDisplayID};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, NSTimer};
use paneleter_core::{Rect, WindowId};

use crate::indicator_geometry::{Outline, outline};
use crate::window_decoration;

struct ViewState {
    outline: Cell<Option<Outline>>,
    toast: bool,
}

define_class!(
    // SAFETY: drawing stays on the main thread and does not retain the graphics context.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ViewState]
    struct IndicatorView;

    impl IndicatorView {
        #[unsafe(method(drawRect:))]
        fn draw(&self, _dirty: NSRect) {
            let bounds = self.bounds();
            if self.ivars().toast {
                NSColor::windowBackgroundColor().colorWithAlphaComponent(0.96).setFill();
                NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(bounds, 14., 14.).fill();
            } else {
                if let Some(style) = self.ivars().outline.get() {
                    let inset = style.path_inset;
                    let rect = NSRect::new(NSPoint::new(inset, inset), NSSize::new(bounds.size.width - 2. * inset, bounds.size.height - 2. * inset));
                    let path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, style.corner_radius, style.corner_radius);
                    path.setLineWidth(style.halo_width);
                    NSColor::colorWithSRGBRed_green_blue_alpha(0.03, 0.05, 0.08, 1.).setStroke();
                    path.stroke();
                    path.setLineWidth(style.line_width);
                    let color = if style.focused {
                        NSColor::colorWithSRGBRed_green_blue_alpha(0., 0.65, 1., 1.)
                    } else {
                        NSColor::colorWithSRGBRed_green_blue_alpha(1., 0.62, 0.08, 1.)
                    };
                    color.setStroke();
                    path.stroke();
                }
            }
        }
    }
);

impl IndicatorView {
    fn new(mtm: MainThreadMarker, toast: bool) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ViewState {
            outline: Cell::new(None),
            toast,
        });
        // SAFETY: NSView's designated initializer and its argument have this signature.
        unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] }
    }
}

struct Overlay {
    panel: Retained<NSPanel>,
    view: Retained<IndicatorView>,
}

impl Overlay {
    fn new(mtm: MainThreadMarker, toast: bool) -> Self {
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(mtm),
            NSRect::ZERO,
            NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
            NSBackingStoreType::Buffered,
            false,
        );
        // SAFETY: Rust owns the window and releases it only after closing.
        unsafe {
            panel.setReleasedWhenClosed(false);
        }
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(toast);
        panel.setIgnoresMouseEvents(true);
        panel.setHidesOnDeactivate(false);
        panel.setFloatingPanel(false);
        panel.setBecomesKeyOnlyIfNeeded(true);
        panel.setExcludedFromWindowsMenu(true);
        panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        panel.setLevel(if toast { 3 } else { 0 });
        let view = IndicatorView::new(mtm, toast);
        panel.setContentView(Some(&view));
        Self { panel, view }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.panel.orderOut(None);
        self.panel.close();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BorderTarget {
    pub window: WindowId,
    pub number: u32,
    pub frame: Rect,
    pub focused: bool,
    pub level: i64,
}

pub(crate) struct Indicators {
    borders: BTreeMap<WindowId, Overlay>,
    previous: Vec<BorderTarget>,
    feedback: Overlay,
    feedback_timer: Option<Retained<NSTimer>>,
    label: Retained<NSTextField>,
    mtm: MainThreadMarker,
}

impl Indicators {
    pub(crate) fn new(mtm: MainThreadMarker) -> Self {
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let feedback = Overlay::new(mtm, true);
        let label = NSTextField::labelWithString(&NSString::from_str(""), mtm);
        label.setFont(Some(&NSFont::systemFontOfSize(12.)));
        label.setTextColor(Some(&NSColor::labelColor()));
        label.setAlignment(NSTextAlignment::Center);
        feedback.view.addSubview(&label);
        Self {
            borders: BTreeMap::new(),
            previous: Vec::new(),
            feedback,
            feedback_timer: None,
            label,
            mtm,
        }
    }

    /// Targets retain the server's front-to-back order. Reordering an unrelated
    /// window must also reorder borders, even when their own frames did not move.
    pub(crate) fn sync(&mut self, targets: Vec<BorderTarget>) {
        self.borders
            .retain(|id, _| targets.iter().any(|target| target.window == *id));
        for target in targets.iter().rev() {
            let radius = window_decoration::corner_radius(target.number).unwrap_or(9.);
            let Some(style) = outline(target.frame, target.focused, radius) else {
                continue;
            };
            let overlay = self
                .borders
                .entry(target.window)
                .or_insert_with(|| Overlay::new(self.mtm, false));
            if !self.previous.contains(target) || overlay.view.ivars().outline.get() != Some(style)
            {
                tracing::debug!(window = ?target.window, radius, focused = target.focused, "updated placement border geometry");
                overlay.view.ivars().outline.set(Some(style));
                overlay.panel.setLevel(target.level as isize);
                overlay
                    .panel
                    .setFrame_display(appkit_frame(style.frame), true);
                overlay.view.setNeedsDisplay(true);
            }
            // AppKit can keep an inactive application's panel behind its
            // entire application group. Order our own window directly so
            // inactive targets retain a visible border as well.
            // AppKit must first publish the backing surface; a server-only
            // order does not make a newly created NSPanel visible.
            if !overlay.panel.isVisible() {
                overlay.panel.orderFrontRegardless();
            }
            if !window_decoration::order_above(overlay.panel.windowNumber() as u32, target.number) {
                overlay
                    .panel
                    .orderWindow_relativeTo(NSWindowOrderingMode::Above, target.number as isize);
            }
        }
        if self.previous != targets {
            tracing::debug!(?targets, "synchronized placement borders");
            if tracing::enabled!(tracing::Level::DEBUG) {
                let server = crate::window_info::on_screen_windows();
                for target in &targets {
                    if let Some(overlay) = self.borders.get(&target.window) {
                        let number = overlay.panel.windowNumber() as u32;
                        let border_index = server.iter().position(|window| window.number == number);
                        let target_index = server
                            .iter()
                            .position(|window| window.number == target.number);
                        tracing::debug!(
                            window = ?target.window, focused = target.focused,
                            ?border_index, ?target_index,
                            "observed placement border stacking"
                        );
                    }
                }
            }
        }
        self.previous = targets;
    }

    pub(crate) fn show_feedback(&mut self, frame: Rect, panel: Option<usize>) {
        if let Some(timer) = self.feedback_timer.take() {
            timer.invalidate();
        }
        let text = panel
            .map(|panel| format!("Placed in Panel {panel}"))
            .unwrap_or_else(|| "Released from panel".into());
        self.label.setStringValue(&NSString::from_str(&text));
        self.label.sizeToFit();
        let width = self.label.frame().size.width + 28.;
        self.label.setFrame(NSRect::new(
            NSPoint::new(14., 7.),
            NSSize::new(width - 28., 16.),
        ));
        let position = Rect {
            x: frame.x + (frame.w - width.round() as i32) / 2,
            y: frame.y + frame.h - 48,
            w: width.round() as i32,
            h: 30,
        };
        self.feedback
            .panel
            .setFrame_display(appkit_frame(position), true);
        self.feedback.panel.orderFrontRegardless();
        let panel = self.feedback.panel.clone();
        let block = RcBlock::new(move |_: NonNull<NSTimer>| panel.orderOut(None));
        // SAFETY: this timer is installed and invalidated on the main thread.
        self.feedback_timer = Some(unsafe {
            NSTimer::scheduledTimerWithTimeInterval_repeats_block(0.85, false, &block)
        });
    }
}

impl Drop for Indicators {
    fn drop(&mut self) {
        if let Some(timer) = &self.feedback_timer {
            timer.invalidate();
        }
    }
}

fn appkit_frame(frame: Rect) -> NSRect {
    let main_height = CGDisplayBounds(CGMainDisplayID()).size.height;
    NSRect::new(
        NSPoint::new(
            f64::from(frame.x),
            main_height - f64::from(frame.y) - f64::from(frame.h),
        ),
        NSSize::new(f64::from(frame.w), f64::from(frame.h)),
    )
}
