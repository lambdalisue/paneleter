use serde::Deserialize;

use crate::BorderColor;

/// The colors of what holding the activation key reveals. The alpha of each
/// color sets how strongly it shows.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OverlayConfig {
    pub panel_fill: BorderColor,
    pub panel_border: BorderColor,
    pub focused_fill: BorderColor,
    pub focused_border: BorderColor,
    pub target_fill: BorderColor,
    pub target_border: BorderColor,
    pub display_fill: BorderColor,
    pub display_border: BorderColor,
    pub card: BorderColor,
}
impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            panel_fill: BorderColor::new([0, 122, 255, 26]),
            panel_border: BorderColor::new([0, 122, 255, 153]),
            focused_fill: BorderColor::new([52, 199, 89, 56]),
            focused_border: BorderColor::new([52, 199, 89, 217]),
            target_fill: BorderColor::new([0, 122, 255, 89]),
            target_border: BorderColor::new([0, 122, 255, 230]),
            display_fill: BorderColor::new([0, 0, 0, 64]),
            display_border: BorderColor::new([255, 255, 255, 102]),
            card: BorderColor::new([0, 0, 0, 191]),
        }
    }
}
