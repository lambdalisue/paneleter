/// The modifiers held when a key was pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Held {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub cmd: bool,
}

const ORDER: [&str; 4] = ["ctrl", "alt", "cmd", "shift"];

fn modifier(name: &str) -> Option<&'static str> {
    match name {
        "ctrl" => Some("ctrl"),
        "alt" | "opt" => Some("alt"),
        "cmd" | "super" => Some("cmd"),
        "shift" => Some("shift"),
        _ => None,
    }
}

fn key(code: &str) -> Option<String> {
    if let Some(letter) = code.strip_prefix("Key") {
        return Some(letter.to_lowercase());
    }
    if let Some(digit) = code.strip_prefix("Digit") {
        return Some(digit.into());
    }
    if let Some(number) = code.strip_prefix('F')
        && let Ok(n @ 1..=20) = number.parse::<u8>()
    {
        return Some(format!("f{n}"));
    }
    Some(
        match code {
            "ArrowLeft" => "left",
            "ArrowRight" => "right",
            "ArrowUp" => "up",
            "ArrowDown" => "down",
            "Space" => "space",
            "Tab" => "tab",
            "Enter" => "return",
            "Escape" => "escape",
            "Backspace" => "backspace",
            "Insert" => "insert",
            "Delete" => "delete",
            "Home" => "home",
            "End" => "end",
            "PageUp" => "pageup",
            "PageDown" => "pagedown",
            _ => return None,
        }
        .into(),
    )
}

/// Writes the key with `code`, pressed while `held`, as a hotkey of the
/// hotkey file, with `mod` for the modifiers of `activation`.
pub fn record(code: &str, held: Held, activation: &str) -> Result<String, String> {
    let key = key(code).ok_or("press a letter, digit, arrow or function key")?;
    let mut down: Vec<&str> = ORDER
        .iter()
        .copied()
        .filter(|name| match *name {
            "ctrl" => held.ctrl,
            "alt" => held.alt,
            "cmd" => held.cmd,
            _ => held.shift,
        })
        .collect();
    if (!key.starts_with('f') || key.len() == 1) && !down.iter().any(|name| *name != "shift") {
        return Err("add a modifier other than Shift, so typing keeps the key".into());
    }
    let activation: Vec<&str> = activation.split('-').filter_map(modifier).collect();
    let mut parts = Vec::new();
    if !activation.is_empty() && activation.iter().all(|name| down.contains(name)) {
        down.retain(|name| !activation.contains(name));
        parts.extend(down.iter().filter(|name| **name != "shift").copied());
        parts.push("mod");
        parts.extend(down.iter().filter(|name| **name == "shift").copied());
    } else {
        parts.extend(down);
    }
    parts.push(&key);
    Ok(parts.join("-"))
}

/// How a hotkey is shown: whether it uses the activation key, and the rest in
/// Mac symbols.
pub fn shown(hotkey: &str) -> (bool, String) {
    let mut uses_activation = false;
    let mut symbols = String::new();
    let parts: Vec<&str> = hotkey.split('-').collect();
    let (key, modifiers) = parts.split_last().unwrap_or((&"", &[]));
    for name in ["ctrl", "alt", "shift", "cmd"] {
        if modifiers.iter().any(|part| modifier(part) == Some(name)) {
            symbols.push_str(match name {
                "ctrl" => "⌃",
                "alt" => "⌥",
                "shift" => "⇧",
                _ => "⌘",
            });
        }
    }
    if modifiers.contains(&"mod") {
        uses_activation = true;
    }
    symbols.push_str(&match *key {
        "left" => "←".into(),
        "right" => "→".into(),
        "up" => "↑".into(),
        "down" => "↓".into(),
        "return" => "↩".into(),
        "space" => "Space".into(),
        "tab" => "⇥".into(),
        "escape" => "⎋".into(),
        "backspace" => "⌫".into(),
        "delete" => "⌦".into(),
        "insert" => "Insert".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "pageup" => "Page Up".into(),
        "pagedown" => "Page Down".into(),
        other => other.to_uppercase(),
    });
    (uses_activation, symbols)
}
