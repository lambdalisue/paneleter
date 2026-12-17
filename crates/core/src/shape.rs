/// The shape class the built-in display rules sort a display into, from its
/// full logical bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayShape {
    Portrait,
    Wide,
    Regular,
}

impl DisplayShape {
    /// The class of a display `width` by `height`, or `None` when either is
    /// not positive.
    pub fn of(width: f64, height: f64) -> Option<Self> {
        if !(width > 0. && height > 0.) {
            return None;
        }
        Some(if width < height {
            Self::Portrait
        } else if width >= 2. * height {
            Self::Wide
        } else {
            Self::Regular
        })
    }

    /// The layouts the built-in rule gives a display of this shape.
    pub fn layouts(self) -> &'static [&'static str] {
        match self {
            Self::Portrait => &["portrait"],
            Self::Wide => &["wide", "wide-center"],
            Self::Regular => &["standard", "standard-left", "standard-right"],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_display_taller_than_wide_is_portrait() {
        assert_eq!(DisplayShape::of(1080., 1920.), Some(DisplayShape::Portrait));
    }

    #[test]
    fn twice_as_wide_as_tall_or_more_is_wide() {
        assert_eq!(DisplayShape::of(3840., 1920.), Some(DisplayShape::Wide));
        assert_eq!(DisplayShape::of(5120., 1440.), Some(DisplayShape::Wide));
        assert_eq!(DisplayShape::of(3839., 1920.), Some(DisplayShape::Regular));
    }

    #[test]
    fn square_and_ordinary_displays_are_regular() {
        assert_eq!(DisplayShape::of(1000., 1000.), Some(DisplayShape::Regular));
        assert_eq!(DisplayShape::of(1512., 982.), Some(DisplayShape::Regular));
    }

    #[test]
    fn a_display_without_area_has_no_shape() {
        assert_eq!(DisplayShape::of(0., 1080.), None);
        assert_eq!(DisplayShape::of(1920., -1.), None);
        assert_eq!(DisplayShape::of(f64::NAN, 1080.), None);
    }

    #[test]
    fn each_shape_gets_its_documented_family() {
        assert_eq!(DisplayShape::Portrait.layouts(), ["portrait"]);
        assert_eq!(DisplayShape::Wide.layouts(), ["wide", "wide-center"]);
        assert_eq!(
            DisplayShape::Regular.layouts(),
            ["standard", "standard-left", "standard-right"]
        );
    }
}
