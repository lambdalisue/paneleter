use serde::Deserialize;

/// An sRGB color with an independent alpha channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BorderColor([u8; 4]);
impl BorderColor {
    pub const fn new(rgba: [u8; 4]) -> Self {
        Self(rgba)
    }
    pub fn components(self) -> [u8; 4] {
        self.0
    }
    pub fn rgba(self, opacity: f64) -> [f64; 4] {
        let [r, g, b, a] = self.0.map(|component| f64::from(component) / 255.);
        [r, g, b, a * opacity]
    }
}
impl<'de> Deserialize<'de> for BorderColor {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let hex = text
            .strip_prefix('#')
            .filter(|hex| matches!(hex.len(), 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(|| serde::de::Error::custom("colors must be #RRGGBB or #RRGGBBAA"))?;
        let bits = u32::from_str_radix(hex, 16).map_err(serde::de::Error::custom)?;
        let rgba = if hex.len() == 6 {
            (bits << 8) | 255
        } else {
            bits
        };
        Ok(Self(rgba.to_be_bytes()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum BorderRadius {
    #[default]
    Auto,
    Fixed(f64),
}
impl BorderRadius {
    pub fn resolve(self, native: f64) -> f64 {
        match self {
            Self::Auto => native,
            Self::Fixed(radius) => radius,
        }
    }
}
impl<'de> Deserialize<'de> for BorderRadius {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Value {
            Name(String),
            Number(f64),
        }
        match Value::deserialize(deserializer)? {
            Value::Name(name) if name == "auto" => Ok(Self::Auto),
            Value::Number(radius) if radius.is_finite() && (0. ..=256.).contains(&radius) => {
                Ok(Self::Fixed(radius))
            }
            _ => Err(serde::de::Error::custom(
                "corner_radius must be auto or a number from 0 through 256",
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BorderConfig {
    pub enabled: bool,
    pub focused_color: BorderColor,
    pub unfocused_color: BorderColor,
    pub focused_width: f64,
    pub unfocused_width: f64,
    pub contrast_color: BorderColor,
    pub contrast_width: f64,
    pub opacity: f64,
    pub offset: f64,
    pub corner_radius: BorderRadius,
}
impl Default for BorderConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            focused_color: BorderColor([0, 166, 255, 255]),
            unfocused_color: BorderColor([255, 158, 20, 255]),
            focused_width: 6.,
            unfocused_width: 4.,
            contrast_color: BorderColor([8, 13, 20, 255]),
            contrast_width: 1.,
            opacity: 1.,
            offset: 0.,
            corner_radius: BorderRadius::Auto,
        }
    }
}
impl BorderConfig {
    pub fn validate(&self) -> Result<(), String> {
        for (field, value, max) in [
            ("focused_width", self.focused_width, 64.),
            ("unfocused_width", self.unfocused_width, 64.),
            ("contrast_width", self.contrast_width, 16.),
            ("opacity", self.opacity, 1.),
            ("offset", self.offset, 64.),
        ] {
            if !value.is_finite() || !(0. ..=max).contains(&value) {
                return Err(format!(
                    "borders.{field} must be a finite number from 0 through {max}"
                ));
            }
        }
        if let BorderRadius::Fixed(radius) = self.corner_radius
            && (!radius.is_finite() || !(0. ..=256.).contains(&radius))
        {
            return Err("borders.corner_radius must be auto or a number from 0 through 256".into());
        }
        Ok(())
    }
}
