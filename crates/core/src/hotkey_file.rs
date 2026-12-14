use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

use serde::Deserialize;

use crate::Request;
use crate::error::{Error, Problem, invalid};

/// A loaded and validated hotkey file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HotkeyFile {
    pub bindings: BTreeMap<Hotkey, Request>,
}

/// Modifiers held together with one key.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hotkey {
    pub modifiers: BTreeSet<Modifier>,
    pub key: Key,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Modifier {
    Ctrl,
    Alt,
    Shift,
    Super,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    /// A letter or digit, as the key types it in the active keyboard
    /// layout.
    Char(char),
    /// A function key, numbered from 1.
    F(u8),
    Left,
    Right,
    Up,
    Down,
    Space,
    Tab,
    Return,
    Escape,
    Backspace,
    Insert,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    #[serde(default)]
    bindings: BTreeMap<String, String>,
}

impl FromStr for HotkeyFile {
    type Err = Error;

    fn from_str(src: &str) -> Result<Self, Self::Err> {
        Self::with_activation(src, &ActivationKey::default())
    }
}
impl HotkeyFile {
    pub fn with_activation(src: &str, activation: &ActivationKey) -> Result<Self, Error> {
        let raw: Raw = toml::from_str(src)?;
        let mut bindings = BTreeMap::new();
        let mut written: BTreeMap<Hotkey, String> = BTreeMap::new();
        let activation = activation.name();
        for (text, command) in raw.bindings {
            let key = format!("bindings.{text}");
            let resolved = text
                .split('-')
                .map(|part| {
                    if part == "mod" {
                        activation.as_str()
                    } else {
                        part
                    }
                })
                .collect::<Vec<_>>()
                .join("-");
            let hotkey: Hotkey = resolved.parse().map_err(|p: Problem| invalid(&key, p.0))?;
            let request: Request = command.parse().map_err(|p: Problem| invalid(&key, p.0))?;
            if let Some(other) = written.get(&hotkey) {
                return Err(invalid(
                    &key,
                    format!("is the same hotkey as `bindings.{other}`"),
                ));
            }
            written.insert(hotkey.clone(), text);
            bindings.insert(hotkey, request);
        }
        Ok(HotkeyFile { bindings })
    }
}

/// The modifiers that together make the activation key, written like the
/// modifiers of a hotkey (`alt`, `alt-super`). Shift cannot stand alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivationKey(BTreeSet<Modifier>);

impl ActivationKey {
    pub fn modifiers(&self) -> Vec<Modifier> {
        self.0.iter().copied().collect()
    }

    fn name(&self) -> String {
        self.0
            .iter()
            .map(|modifier| modifier.name())
            .collect::<Vec<_>>()
            .join("-")
    }
}

impl Default for ActivationKey {
    fn default() -> Self {
        ActivationKey(BTreeSet::from([Modifier::Alt]))
    }
}

impl FromStr for ActivationKey {
    type Err = Problem;

    fn from_str(src: &str) -> Result<Self, Self::Err> {
        let mut modifiers = BTreeSet::new();
        for part in src.split('-') {
            let modifier: Modifier = part
                .parse()
                .map_err(|_| Problem(format!("has `{part}`, which is not a modifier")))?;
            if !modifiers.insert(modifier) {
                return Err(Problem(format!("names `{part}` twice")));
            }
        }
        if modifiers
            .iter()
            .all(|modifier| *modifier == Modifier::Shift)
        {
            return Err(Problem(
                "needs alt, ctrl or super, alone or together with other modifiers".into(),
            ));
        }
        Ok(ActivationKey(modifiers))
    }
}

impl<'de> Deserialize<'de> for ActivationKey {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(|Problem(problem)| {
            serde::de::Error::custom(format!("activation_key {problem}"))
        })
    }
}

impl Modifier {
    fn name(self) -> &'static str {
        match self {
            Modifier::Ctrl => "ctrl",
            Modifier::Alt => "alt",
            Modifier::Shift => "shift",
            Modifier::Super => "super",
        }
    }
}

impl<'de> Deserialize<'de> for Modifier {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

impl FromStr for Modifier {
    type Err = Problem;

    fn from_str(src: &str) -> Result<Self, Self::Err> {
        match src {
            "ctrl" => Ok(Modifier::Ctrl),
            "alt" | "opt" => Ok(Modifier::Alt),
            "shift" => Ok(Modifier::Shift),
            "super" | "cmd" => Ok(Modifier::Super),
            _ => Err(Problem(format!("has an unknown modifier `{src}`"))),
        }
    }
}

impl FromStr for Key {
    type Err = Problem;

    fn from_str(src: &str) -> Result<Self, Self::Err> {
        let key = match src {
            "left" => Key::Left,
            "right" => Key::Right,
            "up" => Key::Up,
            "down" => Key::Down,
            "space" => Key::Space,
            "tab" => Key::Tab,
            "return" => Key::Return,
            "escape" => Key::Escape,
            "backspace" => Key::Backspace,
            "insert" => Key::Insert,
            "delete" => Key::Delete,
            "home" => Key::Home,
            "end" => Key::End,
            "pageup" => Key::PageUp,
            "pagedown" => Key::PageDown,
            _ => {
                let mut chars = src.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) if c.is_ascii_lowercase() || c.is_ascii_digit() => Key::Char(c),
                    _ => src
                        .strip_prefix('f')
                        .and_then(|n| n.parse::<u8>().ok().filter(|f| n == f.to_string()))
                        .filter(|f| (1..=20).contains(f))
                        .map(Key::F)
                        .ok_or_else(|| Problem(format!("has an unknown key `{src}`")))?,
                }
            }
        };
        Ok(key)
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for modifier in &self.modifiers {
            let name = match modifier {
                Modifier::Ctrl => "ctrl",
                Modifier::Alt => "alt",
                Modifier::Shift => "shift",
                Modifier::Super => "super",
            };
            write!(f, "{name}-")?;
        }
        match self.key {
            Key::Char(c) => write!(f, "{c}"),
            Key::F(n) => write!(f, "f{n}"),
            Key::Left => f.write_str("left"),
            Key::Right => f.write_str("right"),
            Key::Up => f.write_str("up"),
            Key::Down => f.write_str("down"),
            Key::Space => f.write_str("space"),
            Key::Tab => f.write_str("tab"),
            Key::Return => f.write_str("return"),
            Key::Escape => f.write_str("escape"),
            Key::Backspace => f.write_str("backspace"),
            Key::Insert => f.write_str("insert"),
            Key::Delete => f.write_str("delete"),
            Key::Home => f.write_str("home"),
            Key::End => f.write_str("end"),
            Key::PageUp => f.write_str("pageup"),
            Key::PageDown => f.write_str("pagedown"),
        }
    }
}

impl FromStr for Hotkey {
    type Err = Problem;

    fn from_str(src: &str) -> Result<Self, Self::Err> {
        if src != src.to_lowercase() {
            return Err(Problem("must be written in lower case".into()));
        }
        let parts: Vec<&str> = src.split('-').collect();
        if parts.iter().any(|part| part.is_empty()) {
            return Err(Problem("has an empty part".into()));
        }
        let (key, modifier_parts) = parts.split_last().expect("split yields a part");
        let mut modifiers = BTreeSet::new();
        for part in modifier_parts {
            let modifier: Modifier = part.parse()?;
            if !modifiers.insert(modifier) {
                return Err(Problem(format!("names `{}` twice", modifier.name())));
            }
        }
        let key: Key = key.parse()?;
        if !matches!(key, Key::F(_)) && modifiers.iter().all(|m| *m == Modifier::Shift) {
            return Err(Problem(
                "needs a modifier other than `shift`, so it never takes a key away from typing"
                    .into(),
            ));
        }
        Ok(Hotkey { modifiers, key })
    }
}

#[cfg(test)]
mod tests;
