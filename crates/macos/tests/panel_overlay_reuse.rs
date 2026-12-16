#[cfg(target_os = "macos")]
#[allow(dead_code, unused_imports)]
#[path = "../src/hint_text.rs"]
mod hint_text;
#[cfg(target_os = "macos")]
#[path = "../src/panel_overlay.rs"]
mod panel_overlay;

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use std::time::Instant;

    use objc2::MainThreadMarker;
    use objc2::rc::autoreleasepool;
    use objc2_app_kit::NSApplication;
    use panel_overlay::PanelOverlay;
    use paneleter_core::{
        Direction, DisplayHint, DisplayId, OverlayConfig, PanelArea, PanelHint, Rect, SpaceId,
    };

    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    let windows = || {
        autoreleasepool(|_| {
            let mut numbers: Vec<_> = app
                .windows()
                .iter()
                .map(|window| window.windowNumber())
                .collect();
            numbers.sort();
            numbers
        })
    };
    let mut hints: Vec<_> = (0..6)
        .map(|index| PanelHint {
            area: PanelArea {
                display: DisplayId(1),
                space: SpaceId(1),
                number: index + 1,
                alias: None,
                frame: Rect {
                    x: (index % 3) as i32 * 300,
                    y: (index / 3) as i32 * 300 + 30,
                    w: 300,
                    h: 300,
                },
            },
            focused: index == 0,
            focus: vec!["alt-h".parse().unwrap()],
            moves: Vec::new(),
            swaps: Vec::new(),
        })
        .collect();
    let mut overlay = PanelOverlay::new(mtm, OverlayConfig::default());
    autoreleasepool(|_| overlay.show(hints.clone(), Vec::new(), None));
    let original = windows();
    assert_eq!(original.len(), 6);

    let started = Instant::now();
    for _ in 0..20 {
        autoreleasepool(|_| {
            overlay.hide();
            overlay.show(hints.clone(), Vec::new(), None);
        });
    }
    let toggle_ms = started.elapsed().as_secs_f64() * 1000.;
    let after_toggling = windows();

    let started = Instant::now();
    for index in 0..20 {
        for (number, hint) in hints.iter_mut().enumerate() {
            hint.focused = number == index % 6;
        }
        autoreleasepool(|_| overlay.show(hints.clone(), Vec::new(), None));
    }
    let focus_ms = started.elapsed().as_secs_f64() * 1000.;
    let after_focusing = windows();
    hints[0].area.alias = Some("updated".into());
    hints[0].area.frame.w = 500;
    hints[0].area.frame.h = 250;
    autoreleasepool(|_| overlay.show(hints.clone(), Vec::new(), None));
    assert_eq!(
        windows(),
        original,
        "layout edits must update the cached windows"
    );
    assert!(autoreleasepool(|_| app.windows().iter().any(|window| {
        window.frame().size.width == 488. && window.frame().size.height == 238.
    })));
    let texts = || {
        autoreleasepool(|_| {
            app.windows()
                .iter()
                .filter_map(|window| window.contentView())
                .flat_map(|view| view_text(&view))
                .collect::<Vec<_>>()
        })
    };
    assert!(texts().contains(&"1 · updated".into()));
    autoreleasepool(|_| {
        overlay.show(
            Vec::new(),
            vec![DisplayHint {
                display: DisplayId(2),
                frame: Rect {
                    x: 0,
                    y: 30,
                    w: 900,
                    h: 600,
                },
                direction: Direction::Right,
                focus: Vec::new(),
                moves: Vec::new(),
            }],
            None,
        )
    });
    assert_eq!(
        windows(),
        vec![original[0]],
        "unused tiles must close while the first is reused"
    );
    assert!(texts().contains(&"→".into()));
    autoreleasepool(|_| overlay.hide());
    let all_hidden = autoreleasepool(|_| app.windows().iter().all(|window| !window.isVisible()));
    autoreleasepool(|_| drop(overlay));
    autoreleasepool(|_| {
        objc2_foundation::NSRunLoop::currentRunLoop().runUntilDate(
            &objc2_foundation::NSDate::dateWithTimeIntervalSinceNow(0.05),
        );
    });
    let after_drop = windows();

    println!("20 Alt toggles: {toggle_ms:.2} ms; 20 focus updates: {focus_ms:.2} ms");
    assert_eq!(
        after_toggling, original,
        "Alt toggles must reuse the native windows"
    );
    assert_eq!(
        after_focusing, original,
        "focus changes must reuse the native windows"
    );
    assert!(all_hidden, "releasing Alt must hide every hint");
    assert!(
        after_drop.is_empty(),
        "dropping the overlay must close its cached windows: {after_drop:?}"
    );
}

#[cfg(target_os = "macos")]
fn view_text(view: &objc2_app_kit::NSView) -> Vec<String> {
    let mut result = Vec::new();
    if let Some(field) = view.downcast_ref::<objc2_app_kit::NSTextField>() {
        result.push(field.stringValue().to_string());
    }
    for child in view.subviews().iter() {
        result.extend(view_text(&child));
    }
    result
}
