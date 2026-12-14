use std::collections::BTreeMap;
use std::ptr::NonNull;
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::NSScreen;
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSBezierPath, NSColor,
    NSCompositingOperation, NSFont, NSPanel, NSRectFillUsingOperation, NSTextAlignment,
    NSTextField, NSView, NSWindowAnimationBehavior, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_core_graphics::{CGDisplayBounds, CGMainDisplayID};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, NSTimer};
use paneleter_core::{Rect, WindowId};

use crate::indicator_geometry::outline;
use crate::server_border::ServerBorder;
use crate::window_decoration;

define_class!(
    // SAFETY: drawing stays on the main thread and does not retain the graphics context.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    struct IndicatorView;

    impl IndicatorView {
        #[unsafe(method(drawRect:))]
        fn draw(&self, _dirty: NSRect) {
            let bounds = self.bounds();
            // Transparent backing must discard the previous stroke when the
            // outline changes strength, size, or corner geometry.
            NSRectFillUsingOperation(bounds, NSCompositingOperation::Clear);
            NSColor::windowBackgroundColor().colorWithAlphaComponent(0.96).setFill();
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(bounds, 14., 14.).fill();
        }
    }
);

impl IndicatorView {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: NSView's designated initializer and its argument have this signature.
        unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] }
    }
}

struct Overlay {
    panel: Retained<NSPanel>,
    view: Retained<IndicatorView>,
}

impl Overlay {
    fn new(mtm: MainThreadMarker) -> Self {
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
        panel.setHasShadow(true);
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
        panel.setLevel(3);
        let view = IndicatorView::new(mtm);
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
    borders: BTreeMap<WindowId, ServerBorder>,
    style: paneleter_core::BorderConfig,
    previous: Vec<BorderTarget>,
    verify_at: Option<Instant>,
    feedback: Overlay,
    feedback_timer: Option<Retained<NSTimer>>,
    label: Retained<NSTextField>,
    mtm: MainThreadMarker,
}

impl Indicators {
    pub(crate) fn new(mtm: MainThreadMarker, style: paneleter_core::BorderConfig) -> Self {
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let feedback = Overlay::new(mtm);
        let label = NSTextField::labelWithString(&NSString::from_str(""), mtm);
        label.setFont(Some(&NSFont::systemFontOfSize(12.)));
        label.setTextColor(Some(&NSColor::labelColor()));
        label.setAlignment(NSTextAlignment::Center);
        feedback.view.addSubview(&label);
        Self {
            borders: BTreeMap::new(),
            style,
            previous: Vec::new(),
            verify_at: None,
            feedback,
            feedback_timer: None,
            label,
            mtm,
        }
    }

    /// Targets retain the server's front-to-back order. Reordering an unrelated
    /// window must also reorder borders, even when their own frames did not move.
    pub(crate) fn borders_enabled(&self) -> bool {
        self.style.enabled
    }

    pub(crate) fn sync(&mut self, targets: Vec<BorderTarget>) {
        if !self.style.enabled {
            self.borders.clear();
            return;
        }
        self.borders
            .retain(|id, _| targets.iter().any(|target| target.window == *id));
        for target in targets.iter().rev() {
            let radius = window_decoration::corner_radius(target.number).unwrap_or(9.);
            let Some(style) = outline(target.frame, target.focused, radius, &self.style) else {
                self.borders.remove(&target.window);
                continue;
            };
            let scale = screen_scale(self.mtm, style.frame);
            if let std::collections::btree_map::Entry::Vacant(entry) =
                self.borders.entry(target.window)
            {
                let Some(border) = ServerBorder::new(self.mtm, style, scale) else {
                    tracing::debug!(window = ?target.window, "could not create independent placement outline");
                    continue;
                };
                entry.insert(border);
            }
            let overlay = self
                .borders
                .get_mut(&target.window)
                .expect("created outline");
            overlay.update(style, target.level, scale, |context, style| {
                use objc2_core_foundation::{CGPoint, CGRect, CGSize};
                use objc2_core_graphics::{CGContext, CGPath};
                let bounds = CGRect::new(
                    CGPoint::new(0., 0.),
                    CGSize::new(style.frame.w.into(), style.frame.h.into()),
                );
                CGContext::clear_rect(Some(context), bounds);
                let inset = style.path_inset;
                let rect = CGRect::new(
                    CGPoint::new(inset, inset),
                    CGSize::new(
                        bounds.size.width - 2. * inset,
                        bounds.size.height - 2. * inset,
                    ),
                );
                // SAFETY: no transform pointer is passed; all dimensions are valid.
                {
                    let path = unsafe {
                        CGPath::with_rounded_rect(
                            rect,
                            style.corner_radius,
                            style.corner_radius,
                            std::ptr::null(),
                        )
                    };
                    if style.halo_width > style.line_width {
                        CGContext::set_line_width(Some(context), style.halo_width);
                        let [r, g, b, a] = style.contrast_color.rgba(style.opacity);
                        CGContext::set_rgb_stroke_color(Some(context), r, g, b, a);
                        CGContext::add_path(Some(context), Some(&path));
                        CGContext::stroke_path(Some(context));
                    }
                    CGContext::set_line_width(Some(context), style.line_width);
                    let [r, g, b, a] = style.color.rgba(style.opacity);
                    CGContext::set_rgb_stroke_color(Some(context), r, g, b, a);
                    CGContext::add_path(Some(context), Some(&path));
                    CGContext::stroke_path(Some(context));
                }
            });
            overlay.order_behind(target.number);
        }
        if self.previous != targets {
            self.verify_at = Some(Instant::now() + Duration::from_millis(500));
        }
        if self
            .verify_at
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.verify_at = None;
            tracing::debug!(?targets, "synchronized placement borders");
            if tracing::enabled!(tracing::Level::DEBUG) {
                let server = crate::window_info::on_screen_windows();
                for target in &targets {
                    if let Some(overlay) = self.borders.get(&target.window) {
                        let number = overlay.number();
                        let border_index = server.iter().position(|window| window.number == number);
                        let target_index = server
                            .iter()
                            .position(|window| window.number == target.number);
                        tracing::debug!(
                            window = ?target.window, focused = target.focused,
                            ?border_index, ?target_index,
                            border_number = number,
                            border_onscreen = ?border_index.map(|index|server[index].onscreen),
                            border_frame = ?border_index.map(|index|server[index].frame),
                            border_spaces = ?crate::spaces::spaces_for_number(number),
                            target_spaces = ?crate::spaces::spaces_for_number(target.number),
                            border_layer = ?border_index.map(|index|server[index].layer),
                            target_layer = ?target_index.map(|index|server[index].layer),
                            "observed placement border stacking"
                        );
                    }
                }
            }
        }
        self.previous = targets;
    }

    pub(crate) fn show_feedback(&mut self, frame: Rect, panel: Option<usize>) {
        let text = panel
            .map(|panel| format!("Placed in Panel {panel}"))
            .unwrap_or_else(|| "Released from panel".into());
        self.present(&text, |height| frame.y + frame.h - height - 18, frame);
    }

    /// Shows `text` briefly in the middle of `frame`.
    pub(crate) fn show_message(&mut self, frame: Rect, text: &str) {
        self.present(text, |height| frame.y + (frame.h - height) / 2, frame);
    }

    /// Shows `text` briefly, centred across `frame` with its top at the `y`
    /// that `top` gives for its height.
    fn present(&mut self, text: &str, top: impl Fn(i32) -> i32, frame: Rect) {
        if let Some(timer) = self.feedback_timer.take() {
            timer.invalidate();
        }
        self.label.setStringValue(&NSString::from_str(text));
        self.label.sizeToFit();
        let width = self.label.frame().size.width + 28.;
        self.label.setFrame(NSRect::new(
            NSPoint::new(14., 7.),
            NSSize::new(width - 28., 16.),
        ));
        let position = Rect {
            x: frame.x + (frame.w - width.round() as i32) / 2,
            y: top(30),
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

fn screen_scale(mtm: MainThreadMarker, frame: Rect) -> f64 {
    let frame = appkit_frame(frame);
    let x = frame.origin.x + frame.size.width / 2.;
    let y = frame.origin.y + frame.size.height / 2.;
    NSScreen::screens(mtm)
        .iter()
        .find(|screen| {
            let bounds = screen.frame();
            x >= bounds.origin.x
                && x < bounds.origin.x + bounds.size.width
                && y >= bounds.origin.y
                && y < bounds.origin.y + bounds.size.height
        })
        .map(|screen| screen.backingScaleFactor())
        .unwrap_or(1.)
}
