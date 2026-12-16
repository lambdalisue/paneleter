use paneleter_core::{Direction, DisplayHint, Hotkey, Key, Modifier, PanelHint};

/// The text a panel shows while the activation key is held: its number and
/// alias, and the shortcuts that lead into it.
pub(crate) fn panel_text(hint: &PanelHint) -> HintText {
    let title = match &hint.area.alias {
        Some(alias) => format!("{} · {alias}", hint.area.number),
        None => hint.area.number.to_string(),
    };
    lines(
        title,
        &[
            ("Focus", &hint.focus),
            ("Move", &hint.moves),
            ("Swap", &hint.swaps),
        ],
    )
}

/// The text another display shows: where it lies and the shortcuts that
/// reach it.
pub(crate) fn display_text(hint: &DisplayHint) -> HintText {
    lines(
        arrow(hint.direction).to_owned(),
        &[("Focus", &hint.focus), ("Move", &hint.moves)],
    )
}

/// A hint's heading and one line per command that has shortcuts.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct HintText {
    pub title: String,
    pub lines: Vec<String>,
}

/// `title` over one line per command that has shortcuts: modifiers and
/// arrows in the symbols macOS menus use, other keys by name.
fn lines(title: String, commands: &[(&str, &Vec<Hotkey>)]) -> HintText {
    let lines = commands
        .iter()
        .filter(|(_, hotkeys)| !hotkeys.is_empty())
        .map(|(label, hotkeys)| {
            let shortcuts: Vec<String> = hotkeys.iter().map(symbols).collect();
            format!("{label}\t{}", shortcuts.join("   "))
        })
        .collect();
    HintText { title, lines }
}

fn arrow(direction: Direction) -> &'static str {
    match direction {
        Direction::Left => "←",
        Direction::Right => "→",
        Direction::Up => "↑",
        Direction::Down => "↓",
    }
}

fn symbols(hotkey: &Hotkey) -> String {
    const ORDER: [(Modifier, &str); 4] = [
        (Modifier::Ctrl, "⌃"),
        (Modifier::Alt, "⌥"),
        (Modifier::Shift, "⇧"),
        (Modifier::Super, "⌘"),
    ];
    let modifiers: String = ORDER
        .iter()
        .filter(|(modifier, _)| hotkey.modifiers.contains(modifier))
        .map(|(_, symbol)| *symbol)
        .collect();
    let key = match hotkey.key {
        Key::Char(c) => c.to_uppercase().to_string(),
        Key::F(n) => format!("F{n}"),
        Key::Left => "←".into(),
        Key::Right => "→".into(),
        Key::Up => "↑".into(),
        Key::Down => "↓".into(),
        Key::Space => "Space".into(),
        Key::Tab => "Tab".into(),
        Key::Return => "Return".into(),
        Key::Escape => "Escape".into(),
        Key::Backspace => "Backspace".into(),
        Key::Insert => "Insert".into(),
        Key::Delete => "Delete".into(),
        Key::Home => "Home".into(),
        Key::End => "End".into(),
        Key::PageUp => "PageUp".into(),
        Key::PageDown => "PageDown".into(),
    };
    modifiers + &key
}

#[cfg(test)]
#[path = "hint_text/tests.rs"]
mod tests;
