use paneleter_core::{AttributeValue, Attributes, DisplayShape};
use paneleter_settings::{
    Comparison, Condition, DisplayRule, LayoutSource, Selection, built_in_rule, layout_source,
};

fn display(name: &str, width: f64, height: f64) -> Attributes {
    Attributes::from([
        ("name".into(), AttributeValue::String(name.into())),
        ("size.width".into(), AttributeValue::Number(width)),
        ("size.height".into(), AttributeValue::Number(height)),
    ])
}

fn rule(
    name: &str,
    selection: Selection,
    conditions: Vec<Condition>,
    layouts: &[&str],
) -> DisplayRule {
    DisplayRule {
        name: name.into(),
        selection,
        conditions,
        layouts: layouts.iter().map(|&l| l.into()).collect(),
        layout: None,
    }
}

fn named(display: &str) -> Condition {
    Condition::new("name", Comparison::Equals(display.into()))
}

#[test]
fn without_rules_a_display_follows_the_built_in_rule_for_its_shape() {
    let displays = [
        display("Built-in", 1512., 982.),
        display("Tall", 1080., 1920.),
    ];
    let all: Vec<&Attributes> = displays.iter().collect();
    assert_eq!(
        layout_source(&[], &all, 0),
        LayoutSource::BuiltIn(DisplayShape::Regular)
    );
    assert_eq!(
        layout_source(&[], &all, 1),
        LayoutSource::BuiltIn(DisplayShape::Portrait)
    );
}

#[test]
fn the_first_rule_with_layouts_that_fits_decides() {
    let displays = [display("LG", 3440., 1440.)];
    let all: Vec<&Attributes> = displays.iter().collect();
    let rules = [
        rule("other", Selection::All, vec![named("Studio")], &["wide"]),
        rule(
            "office",
            Selection::All,
            vec![named("LG")],
            &["wide-center"],
        ),
        rule("later", Selection::All, vec![named("LG")], &["wide"]),
    ];
    assert_eq!(layout_source(&rules, &all, 0), LayoutSource::Rule(1));
}

#[test]
fn a_rule_without_layouts_does_not_decide() {
    let displays = [display("LG", 3440., 1440.)];
    let all: Vec<&Attributes> = displays.iter().collect();
    let rules = [rule("switch only", Selection::All, vec![named("LG")], &[])];
    assert_eq!(
        layout_source(&rules, &all, 0),
        LayoutSource::BuiltIn(DisplayShape::Wide)
    );
}

#[test]
fn a_unique_rule_that_fits_several_displays_decides_none() {
    let displays = [display("Twin", 1920., 1080.), display("Twin", 1920., 1080.)];
    let all: Vec<&Attributes> = displays.iter().collect();
    let rules = [rule(
        "twin",
        Selection::Unique,
        vec![named("Twin")],
        &["standard"],
    )];
    assert_eq!(
        layout_source(&rules, &all, 0),
        LayoutSource::BuiltIn(DisplayShape::Regular)
    );
}

#[test]
fn a_display_of_unknown_size_and_no_rule_has_no_layouts() {
    let displays = [Attributes::from([(
        "name".into(),
        AttributeValue::String("?".into()),
    )])];
    let all: Vec<&Attributes> = displays.iter().collect();
    assert_eq!(layout_source(&[], &all, 0), LayoutSource::Nothing);
}

/// A display as Paneleter observes it, with the shape attributes it derives.
fn observed(width: f64, height: f64) -> Attributes {
    let mut attributes = display("any", width, height);
    let orientation = if width > height {
        "landscape"
    } else if height > width {
        "portrait"
    } else {
        "square"
    };
    attributes.insert(
        "orientation".into(),
        AttributeValue::String(orientation.into()),
    );
    attributes.insert(
        "aspect_ratio".into(),
        AttributeValue::Number(width / height),
    );
    attributes
}

#[test]
fn a_copied_built_in_rule_fits_the_displays_of_its_shape_and_no_others() {
    let sizes = [
        (1080., 1920.),
        (1440., 2560.),
        (3440., 1440.),
        (3840., 1920.),
        (1512., 982.),
        (1920., 1080.),
        (1000., 1000.),
    ];
    for shape in [
        DisplayShape::Portrait,
        DisplayShape::Wide,
        DisplayShape::Regular,
    ] {
        let rule = built_in_rule(shape);
        assert_eq!(rule.layouts, shape.layouts());
        for (width, height) in sizes {
            let attributes = observed(width, height);
            let fits = rule.conditions.iter().all(|c| c.matches(&attributes));
            assert_eq!(
                fits,
                DisplayShape::of(width, height) == Some(shape),
                "{shape:?} copy on {width}x{height}"
            );
        }
    }
}
