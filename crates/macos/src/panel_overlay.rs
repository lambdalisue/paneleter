use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSBox, NSBoxType, NSColor, NSFont, NSPanel, NSTextAlignment, NSTextField,
    NSTitlePosition, NSWindowAnimationBehavior, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_core_graphics::{CGDisplayBounds, CGMainDisplayID};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use paneleter_core::{BorderColor, DisplayHint, OverlayConfig, PanelArea, PanelHint, Rect};

use crate::hint_text::{HintText, display_text, panel_text};

/// Keeps neighbouring panels apart when the layout has no gaps.
const INSET: i32 = 6;

#[derive(PartialEq)]
enum Content {
    Panel(PanelHint),
    /// Another display, covered whole with how to get there.
    Hint(DisplayHint),
}

impl Content {
    fn frame(&self) -> Rect {
        match self {
            Self::Panel(hint) => hint.area.frame,
            Self::Hint(hint) => hint.frame,
        }
    }

    fn text(&self) -> HintText {
        match self {
            Self::Panel(hint) => panel_text(hint),
            Self::Hint(hint) => display_text(hint),
        }
    }
}

struct Tile {
    content: Content,
    window: Retained<NSPanel>,
    shape: Retained<NSBox>,
}

impl Tile {
    fn update(&mut self, content: Content, mtm: MainThreadMarker, style: &OverlayConfig) {
        let before = self.content.frame();
        let frame = content.frame();
        if before != frame {
            self.window
                .setFrame_display(appkit_frame(inset_frame(frame)), true);
        }
        let text = content.text();
        if (before.w, before.h) != (frame.w, frame.h) || self.content.text() != text {
            if let Some(view) = self.shape.contentView() {
                let children = view.subviews();
                for child in children.iter() {
                    child.removeFromSuperview();
                }
                view.addSubview(&card(mtm, &text, inset_frame(frame), style.card));
            }
        }
        self.content = content;
    }
}

/// The base panels shown while the activation key is held, with the
/// candidate destination of a drag highlighted, and the other displays
/// covered with the shortcuts that reach them.
pub(crate) struct PanelOverlay {
    tiles: Vec<Tile>,
    highlighted: Option<(paneleter_core::DisplayId, usize)>,
    style: OverlayConfig,
    mtm: MainThreadMarker,
    visible: bool,
}

impl PanelOverlay {
    pub(crate) fn new(mtm: MainThreadMarker, style: OverlayConfig) -> Self {
        Self {
            tiles: Vec::new(),
            highlighted: None,
            style,
            mtm,
            visible: false,
        }
    }

    pub(crate) fn show(
        &mut self,
        panels: Vec<PanelHint>,
        displays: Vec<DisplayHint>,
        highlighted: Option<&PanelArea>,
    ) {
        let contents: Vec<Content> = panels
            .into_iter()
            .map(Content::Panel)
            .chain(displays.into_iter().map(Content::Hint))
            .collect();
        let changed = !self
            .tiles
            .iter()
            .map(|tile| &tile.content)
            .eq(contents.iter());
        let previous_len = self.tiles.len();
        if changed {
            if self.tiles.len() > contents.len() {
                for tile in self.tiles.drain(contents.len()..) {
                    tile.window.orderOut(None);
                    tile.window.close();
                }
            }
            for (index, content) in contents.into_iter().enumerate() {
                if let Some(tile) = self.tiles.get_mut(index) {
                    if tile.content != content {
                        tile.update(content, self.mtm, &self.style);
                    }
                } else {
                    let tile = self.tile(content);
                    self.tiles.push(tile);
                }
            }
        }
        if !self.visible {
            for tile in &self.tiles {
                tile.window.orderFrontRegardless();
            }
        } else {
            for tile in self.tiles.iter().skip(previous_len) {
                tile.window.orderFrontRegardless();
            }
        }
        self.visible = true;
        let highlighted = highlighted.map(|area| (area.display, area.number));
        if changed || highlighted != self.highlighted {
            for tile in &self.tiles {
                match &tile.content {
                    Content::Panel(hint) => {
                        let area = &hint.area;
                        let targeted = highlighted == Some((area.display, area.number));
                        paint(&tile.shape, &self.style, hint.focused, targeted);
                    }
                    Content::Hint(_) => paint_hint(&tile.shape, &self.style),
                }
            }
            self.highlighted = highlighted;
        }
    }

    pub(crate) fn hide(&mut self) {
        if !self.visible {
            return;
        }
        for tile in &self.tiles {
            tile.window.orderOut(None);
        }
        self.visible = false;
    }

    fn tile(&self, content: Content) -> Tile {
        let text = content.text();
        let frame = inset_frame(content.frame());
        let window = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(self.mtm),
            appkit_frame(frame),
            NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
            NSBackingStoreType::Buffered,
            false,
        );
        // SAFETY: Rust owns the window and releases it only after closing.
        unsafe {
            window.setReleasedWhenClosed(false);
        }
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setHasShadow(false);
        window.setIgnoresMouseEvents(true);
        window.setHidesOnDeactivate(false);
        window.setBecomesKeyOnlyIfNeeded(true);
        window.setExcludedFromWindowsMenu(true);
        window.setAnimationBehavior(NSWindowAnimationBehavior::None);
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        window.setLevel(3);
        let shape = NSBox::new(self.mtm);
        shape.setBoxType(NSBoxType::Custom);
        shape.setTitlePosition(NSTitlePosition::NoTitle);
        shape.setCornerRadius(12.);
        shape.setContentViewMargins(NSSize::new(0., 0.));
        match &content {
            Content::Panel(hint) => paint(&shape, &self.style, hint.focused, false),
            Content::Hint(_) => paint_hint(&shape, &self.style),
        }
        if let Some(view) = shape.contentView() {
            view.addSubview(&card(self.mtm, &text, frame, self.style.card));
        }
        window.setContentView(Some(&shape));
        Tile {
            content,
            window,
            shape,
        }
    }
}

impl Drop for PanelOverlay {
    fn drop(&mut self) {
        for tile in self.tiles.drain(..) {
            tile.window.orderOut(None);
            tile.window.close();
        }
    }
}

fn inset_frame(outer: Rect) -> Rect {
    Rect {
        x: outer.x + INSET,
        y: outer.y + INSET,
        w: (outer.w - 2 * INSET).max(1),
        h: (outer.h - 2 * INSET).max(1),
    }
}

/// Paints a panel: a drag's target over the focused window's panel, and that
/// over the rest.
fn paint(shape: &NSBox, style: &OverlayConfig, focused: bool, targeted: bool) {
    let (fill, border, width) = if targeted {
        (style.target_fill, style.target_border, 4.)
    } else if focused {
        (style.focused_fill, style.focused_border, 3.)
    } else {
        (style.panel_fill, style.panel_border, 1.5)
    };
    shape.setFillColor(&color(fill));
    shape.setBorderColor(&color(border));
    shape.setBorderWidth(width);
}

fn color(color: BorderColor) -> Retained<NSColor> {
    let [r, g, b, a] = color.rgba(1.);
    NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, a)
}

/// An opaque card holding `text`, centred in a tile of `frame`'s size, so the
/// text stays legible over whatever the tile covers.
fn card(mtm: MainThreadMarker, text: &HintText, frame: Rect, fill: BorderColor) -> Retained<NSBox> {
    const PADDING: f64 = 18.;
    const SPACING: f64 = 8.;
    let label = |string: &str, font: Retained<NSFont>, color: Retained<NSColor>| {
        let label = NSTextField::labelWithString(&NSString::from_str(string), mtm);
        label.setFont(Some(&font));
        label.setTextColor(Some(&color));
        label.sizeToFit();
        label
    };
    let title = label(
        &text.title,
        NSFont::boldSystemFontOfSize(30.),
        NSColor::whiteColor(),
    );
    let (names, keys): (Vec<&str>, Vec<&str>) = text
        .lines
        .iter()
        .filter_map(|line| line.split_once('\t'))
        .unzip();
    let names = label(
        &names.join("\n"),
        NSFont::systemFontOfSize(17.),
        NSColor::whiteColor().colorWithAlphaComponent(0.7),
    );
    names.setAlignment(NSTextAlignment::Right);
    let keys = label(
        &keys.join("\n"),
        NSFont::boldSystemFontOfSize(17.),
        NSColor::whiteColor(),
    );
    let title_size = title.frame().size;
    let names_size = names.frame().size;
    let keys_size = keys.frame().size;
    let has_lines = !text.lines.is_empty();
    let body_width = if has_lines {
        names_size.width + 14. + keys_size.width
    } else {
        0.
    };
    let body_height = if has_lines {
        names_size.height.max(keys_size.height)
    } else {
        0.
    };
    let width = title_size.width.max(body_width) + 2. * PADDING;
    let height =
        title_size.height + if has_lines { SPACING + body_height } else { 0. } + 2. * PADDING;
    let card = NSBox::new(mtm);
    card.setBoxType(NSBoxType::Custom);
    card.setTitlePosition(NSTitlePosition::NoTitle);
    card.setCornerRadius(14.);
    card.setContentViewMargins(NSSize::new(0., 0.));
    card.setFillColor(&color(fill));
    card.setBorderColor(&NSColor::whiteColor().colorWithAlphaComponent(0.25));
    card.setBorderWidth(1.);
    card.setFrame(NSRect::new(
        NSPoint::new(
            ((f64::from(frame.w) - width) / 2.).max(0.),
            ((f64::from(frame.h) - height) / 2.).max(0.),
        ),
        NSSize::new(width, height),
    ));
    title.setFrameOrigin(NSPoint::new(
        (width - title_size.width) / 2.,
        height - PADDING - title_size.height,
    ));
    let left = (width - body_width) / 2.;
    names.setFrameOrigin(NSPoint::new(left, PADDING));
    keys.setFrameOrigin(NSPoint::new(left + names_size.width + 14., PADDING));
    if let Some(view) = card.contentView() {
        view.addSubview(&title);
        if has_lines {
            view.addSubview(&names);
            view.addSubview(&keys);
        }
    }
    card
}

fn paint_hint(shape: &NSBox, style: &OverlayConfig) {
    shape.setFillColor(&color(style.display_fill));
    shape.setBorderColor(&color(style.display_border));
    shape.setBorderWidth(2.);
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
