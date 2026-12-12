//! Exercises the macOS layer on a real desktop.
//!
//! ```text
//! cargo run -p paneleter-macos --example probe                   # list displays and windows
//! cargo run -p paneleter-macos --example probe -- move N X Y W H # move window N of the list
//! cargo run -p paneleter-macos --example probe -- watch SECONDS  # move the focused window, then report every change
//! ```

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("the probe runs on macOS only");
}

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    probe::run(std::env::args().skip(1).collect())
}

#[cfg(target_os = "macos")]
mod probe {
    use std::cell::RefCell;
    use std::process::ExitCode;
    use std::rc::Rc;

    use objc2::MainThreadMarker;
    use objc2_core_foundation::{CFRunLoop, kCFRunLoopDefaultMode};
    use paneleter_core::Rect;
    use paneleter_macos::{
        Change, Observer, OwnFrames, Window, application_windows, applications, displays,
        focused_window, frontmost_application, is_trusted, window_spaces,
    };

    pub fn run(args: Vec<String>) -> ExitCode {
        if !is_trusted(true) {
            eprintln!(
                "grant the Accessibility permission to the app running this command, then run it again"
            );
            return ExitCode::FAILURE;
        }
        let mtm = MainThreadMarker::new().expect("the probe runs on the main thread");
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match args.as_slice() {
            [] => list(mtm),
            ["move", n, x, y, w, h] => {
                let parse = |s: &str| s.parse::<i32>().ok();
                let (Some(n), Some(x), Some(y), Some(w), Some(h)) = (
                    n.parse::<usize>().ok(),
                    parse(x),
                    parse(y),
                    parse(w),
                    parse(h),
                ) else {
                    eprintln!("move takes a window number and four integers");
                    return ExitCode::FAILURE;
                };
                let Some((_, window)) = windows().into_iter().nth(n) else {
                    eprintln!("no window {n}");
                    return ExitCode::FAILURE;
                };
                let asked = Rect { x, y, w, h };
                println!("asked   {asked:?}");
                println!("applied {:?}", window.set_frame(asked));
            }
            ["watch", seconds] => {
                let Ok(seconds) = seconds.parse::<f64>() else {
                    eprintln!("watch takes a number of seconds");
                    return ExitCode::FAILURE;
                };
                watch(seconds);
            }
            _ => {
                eprintln!("usage: probe [move N X Y W H | watch SECONDS]");
                return ExitCode::FAILURE;
            }
        }
        ExitCode::SUCCESS
    }

    fn windows() -> Vec<(String, Window)> {
        applications()
            .into_iter()
            .flat_map(|app| {
                application_windows(app.pid)
                    .into_iter()
                    .filter(Window::is_standard)
                    .map(move |window| (app.name.clone(), window))
            })
            .collect()
    }

    fn list(mtm: MainThreadMarker) {
        println!("displays:");
        for display in displays(mtm) {
            println!(
                "  {:?} {:?} {:?} {:?}",
                display.id, display.name, display.frame, display.space
            );
        }
        let focused = frontmost_application().and_then(|pid| focused_window(pid).ok());
        println!("windows:");
        for (n, (app, window)) in windows().into_iter().enumerate() {
            let mark = if focused.as_ref() == Some(&window) {
                "*"
            } else {
                " "
            };
            println!(
                "{mark} {n:>3} {app} — {:?} {:?} space {:?}",
                window.title().unwrap_or_default(),
                window.frame(),
                window_spaces(&window)
            );
        }
    }

    /// Moves the focused window by 40 points, then reports every change for
    /// `seconds`, telling the probe's own move apart from the user's.
    fn watch(seconds: f64) {
        let own: Rc<RefCell<OwnFrames<usize>>> = Rc::default();
        let known: Rc<RefCell<Vec<Window>>> = Rc::default();
        let key = {
            let known = known.clone();
            move |window: &Window| {
                let mut known = known.borrow_mut();
                known.iter().position(|w| w == window).unwrap_or_else(|| {
                    known.push(window.clone());
                    known.len() - 1
                })
            }
        };
        println!(
            "focused window before observing: {:?}",
            frontmost_application().map(|pid| focused_window(pid).map(|w| w.title()))
        );
        let observers: Vec<Observer> = applications()
            .into_iter()
            .filter_map(|app| {
                let own = own.clone();
                let key = key.clone();
                let name = app.name.clone();
                let observer = Observer::new(app.pid, move |change, window| {
                    let id = key(&window);
                    let frame = window.frame();
                    let whose = match (change, frame) {
                        (Change::Moved | Change::Resized, Some(frame)) => {
                            if own.borrow_mut().is_own(&id, frame) {
                                "own"
                            } else {
                                "user"
                            }
                        }
                        _ => "-",
                    };
                    println!("{name} #{id} {change:?} {whose} {frame:?}");
                })?;
                if !observer.rejected().is_empty() {
                    println!("{} rejected {:?}", app.name, observer.rejected());
                }
                for window in application_windows(app.pid)
                    .into_iter()
                    .filter(Window::is_standard)
                {
                    if let Err(code) = observer.watch(&window) {
                        println!("{} rejected watching a window: {code}", app.name);
                    }
                }
                Some(observer)
            })
            .collect();
        println!("observing {} applications", observers.len());
        let focused = frontmost_application().map(focused_window);
        println!(
            "focused window after observing: {:?}",
            focused.as_ref().map(|w| w.as_ref().map(Window::title))
        );
        let focused = focused.and_then(Result::ok);
        let frame = focused.as_ref().and_then(Window::frame);
        println!("its frame: {frame:?}");
        if let (Some(window), Some(frame)) = (focused, frame) {
            let target = Rect {
                x: frame.x + 40,
                y: frame.y + 40,
                ..frame
            };
            let applied = window.set_frame(target);
            println!("asked {target:?}, applied {applied:?}");
            if let Some(applied) = applied {
                own.borrow_mut().record(key(&window), applied);
            }
        }
        let started = std::time::Instant::now();
        let result = CFRunLoop::run_in_mode(unsafe { kCFRunLoopDefaultMode }, seconds, false);
        println!(
            "run loop ended after {:.1}s: {result:?}",
            started.elapsed().as_secs_f64()
        );
        drop(observers);
    }
}
