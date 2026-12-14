use std::cell::{OnceCell, RefCell};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSBezierPath, NSColor, NSImage, NSMenu, NSMenuItem, NSStatusBar, NSStatusBarButton,
    NSStatusItem, NSVariableStatusItemLength,
};
use objc2_foundation::{NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, ns_string};

struct Actions {
    settings: RefCell<Box<dyn FnMut()>>,
    /// Pauses or resumes, and answers whether paneleter is paused afterwards.
    toggle: RefCell<Box<dyn FnMut() -> bool>>,
    quit: RefCell<Box<dyn FnMut()>>,
    pause_item: OnceCell<Retained<NSMenuItem>>,
    note_item: OnceCell<Retained<NSMenuItem>>,
    button: OnceCell<Retained<NSStatusBarButton>>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and the actions run
    // on the main thread, where AppKit sends menu actions.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PaneleterStatusMenuTarget"]
    #[ivars = Actions]
    struct MenuTarget;

    impl MenuTarget {
        #[unsafe(method(openSettings:))]
        fn open_settings(&self, _sender: Option<&AnyObject>) {
            (self.ivars().settings.borrow_mut())();
        }

        #[unsafe(method(togglePause:))]
        fn toggle_pause(&self, _sender: Option<&AnyObject>) {
            let paused = (self.ivars().toggle.borrow_mut())();
            self.show(paused);
        }

        #[unsafe(method(quit:))]
        fn quit(&self, _sender: Option<&AnyObject>) {
            (self.ivars().quit.borrow_mut())();
        }
    }

    unsafe impl NSObjectProtocol for MenuTarget {}
);

impl MenuTarget {
    fn show(&self, paused: bool) {
        if let Some(item) = self.ivars().pause_item.get() {
            item.setTitle(&NSString::from_str(if paused {
                "Resume Paneleter"
            } else {
                "Pause Paneleter"
            }));
        }
        if let Some(button) = self.ivars().button.get() {
            button.setAppearsDisabled(paused);
        }
    }
}

/// The menu bar item shown while paneleter runs, with a menu to open the
/// settings window, pause, resume and quit it.
pub struct StatusItem {
    item: Retained<NSStatusItem>,
    target: Retained<MenuTarget>,
}

impl StatusItem {
    /// Adds the item to the menu bar. `settings` opens the settings window;
    /// `toggle` pauses or resumes and returns whether paneleter is paused
    /// afterwards; `quit` ends it.
    pub fn new(
        mtm: MainThreadMarker,
        settings: impl FnMut() + 'static,
        toggle: impl FnMut() -> bool + 'static,
        quit: impl FnMut() + 'static,
    ) -> Self {
        let target = MenuTarget::alloc(mtm).set_ivars(Actions {
            settings: RefCell::new(Box::new(settings)),
            toggle: RefCell::new(Box::new(toggle)),
            quit: RefCell::new(Box::new(quit)),
            pause_item: OnceCell::new(),
            note_item: OnceCell::new(),
            button: OnceCell::new(),
        });
        // SAFETY: NSObject's designated initializer takes no arguments.
        let target: Retained<MenuTarget> = unsafe { msg_send![super(target), init] };
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        if let Some(button) = item.button(mtm) {
            button.setImage(Some(&glyph()));
            button.setToolTip(Some(ns_string!("Paneleter")));
            let _ = target.ivars().button.set(button);
        }
        let menu = NSMenu::new(mtm);
        let entry = |title: &NSString, action| {
            // SAFETY: the action names a method of the target, which outlives
            // the menu, since both are kept by this item.
            unsafe {
                let entry = NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    title,
                    Some(action),
                    ns_string!(""),
                );
                entry.setTarget(Some(&target));
                entry
            }
        };
        let note = NSMenuItem::new(mtm);
        note.setEnabled(false);
        note.setHidden(true);
        menu.addItem(&note);
        let _ = target.ivars().note_item.set(note);
        let settings = entry(ns_string!("Settings…"), sel!(openSettings:));
        settings.setKeyEquivalent(ns_string!(","));
        menu.addItem(&settings);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        let pause = entry(ns_string!("Pause Paneleter"), sel!(togglePause:));
        menu.addItem(&pause);
        let _ = target.ivars().pause_item.set(pause);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        menu.addItem(&entry(ns_string!("Quit Paneleter"), sel!(quit:)));
        item.setMenu(Some(&menu));
        StatusItem { item, target }
    }
}

impl StatusItem {
    /// Shows `note` at the top of the menu, or removes the note with `None`.
    pub fn show_note(&self, note: Option<&str>) {
        if let Some(item) = self.target.ivars().note_item.get() {
            item.setTitle(&NSString::from_str(note.unwrap_or("")));
            item.setHidden(note.is_none());
        }
    }

    /// Shows whether paneleter is paused, as after the pause item was chosen.
    pub fn show_paused(&self, paused: bool) {
        self.target.show(paused);
    }
}

impl Drop for StatusItem {
    fn drop(&mut self) {
        NSStatusBar::systemStatusBar().removeStatusItem(&self.item);
    }
}

/// The menu bar glyph: a filled column beside an empty column and a column
/// of two panels, drawn as a template so the menu bar tints it.
fn glyph() -> Retained<NSImage> {
    let draw = RcBlock::new(|_: NSRect| {
        let rounded = |x: f64, y: f64, w: f64, h: f64, r: f64| {
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                NSRect::new(NSPoint::new(x, y), NSSize::new(w, h)),
                r,
                r,
            )
        };
        NSColor::blackColor().set();
        rounded(1.5, 3., 4.5, 12., 1.2).fill();
        for (x, y, w, h) in [
            (7.5, 3.6, 4., 10.8),
            (13., 3.6, 3.5, 4.8),
            (13., 9.6, 3.5, 4.8),
        ] {
            let outline = rounded(x, y, w, h, 1.);
            outline.setLineWidth(1.2);
            outline.stroke();
        }
        Bool::YES
    });
    let image = NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(18., 18.), true, &draw);
    image.setTemplate(true);
    image
}
