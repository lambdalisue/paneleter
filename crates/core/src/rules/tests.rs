use super::*;

fn attrs(pairs: &[(&str, AttributeValue)]) -> Attributes {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.clone()))
        .collect()
}
fn text(value: &str) -> AttributeValue {
    AttributeValue::String(value.into())
}
fn num(value: f64) -> AttributeValue {
    AttributeValue::Number(value)
}
fn observations() -> RuleObservations {
    RuleObservations {
        displays: vec![
            ObservedDisplay::new(
                DisplayId(1),
                attrs(&[
                    ("name", text("Wide")),
                    ("identifier", text("uuid-wide")),
                    ("size.width", num(1920.)),
                    ("size.height", num(1080.)),
                    ("work_area.size.height", num(1000.)),
                ]),
            ),
            ObservedDisplay::new(
                DisplayId(2),
                attrs(&[
                    ("name", text("Tall")),
                    ("size.width", num(1080.)),
                    ("size.height", num(1920.)),
                ]),
            ),
        ],
        windows: vec![ObservedWindow {
            id: WindowId(1),
            attributes: attrs(&[
                ("application.identifier", text("com.apple.Safari")),
                ("title", text("日本語 Documentation")),
                ("size.width", num(800.5)),
                ("position.x", num(-100.)),
                ("metadata.macos.subrole", text("AXStandardWindow")),
            ]),
        }],
    }
}
fn config(conditions: &str) -> String {
    format!(
        r#"version=1
[[display_rules]]
name='wide'
match=[{{field='orientation',equals='landscape'}}]
selection='unique'
[[window_rules]]
match=[{conditions}]
display='wide'
panel=2
"#
    )
}
fn applies(conditions: &str) -> bool {
    let rules: RuleSet = config(conditions).parse().unwrap();
    !rules.resolve(&observations()).placements.is_empty()
}

#[test]
fn exact_regex_and_numeric_conditions_share_and_semantics() {
    assert!(applies(
        "{field='application.identifier',equals='com.apple.Safari'},{field='title',regex='日本語.*Documentation'},{field='size.width',range=[800,801]},{field='position.x',near=-101,tolerance=1}"
    ));
    assert!(!applies(
        "{field='application.identifier',equals='com.apple.safari'}"
    ));
    assert!(applies("{field='title',regex='(?i)documentation'}"));
    assert!(!applies("{field='title',regex='^Documentation$'}"));
}
#[test]
fn ranges_are_inclusive_fractional_and_near_is_absolute() {
    assert!(applies("{field='size.width',range=[800.5,800.5]}"));
    assert!(!applies("{field='size.width',near=800,tolerance=0.49}"));
    assert!(applies("{field='size.width',near=800.5,tolerance=0}"));
}
#[test]
fn missing_or_wrongly_typed_metadata_never_becomes_a_wildcard() {
    assert!(!applies(
        "{field='metadata.windows.class',equals='Browser'}"
    ));
    assert!(!applies("{field='metadata.macos.unknown',regex='.*'}"));
    assert!(
        config("{field='metadata.macos.subrole',equals=1}")
            .parse::<RuleSet>()
            .is_err()
    );
}
#[test]
fn orientation_uses_full_rotated_bounds_including_square_displays() {
    let mut display = ObservedDisplay::new(
        DisplayId(3),
        attrs(&[("size.width", num(1000.)), ("size.height", num(1000.))]),
    );
    assert_eq!(display.attributes["orientation"], text("square"));
    display = ObservedDisplay::new(
        DisplayId(3),
        attrs(&[
            ("size.width", num(900.)),
            ("size.height", num(1200.)),
            ("work_area.size.height", num(800.)),
        ]),
    );
    assert_eq!(display.attributes["orientation"], text("portrait"));
}
#[test]
fn invalid_conditions_and_references_reject_the_complete_file() {
    for condition in [
        "{field='title',regex='['}",
        "{field='title',regex='(?=x)'}",
        "{field='title',range=[0,1]}",
        "{field='size.width',equals='800'}",
        "{field='size.width',range=[3,2]}",
        "{field='size.width',near=1,tolerance=-1}",
        "{field='size.width',near=1}",
        "{field='size.width',tolerance=1}",
        "{field='title',equals='x',regex='x'}",
        "{field='tittle',equals='x'}",
    ] {
        assert!(config(condition).parse::<RuleSet>().is_err(), "{condition}");
    }
    assert!(
        config("{field='title',equals='x'}")
            .replace("display='wide'", "display='missing'")
            .parse::<RuleSet>()
            .is_err()
    );
    assert!(
        config("{field='title',equals='x'}")
            .replace("version=1", "version=99")
            .parse::<RuleSet>()
            .is_err()
    );
}
#[test]
fn first_matching_window_action_wins_even_if_its_destination_is_ambiguous() {
    let source = config("{field='title',regex='.'}")
        .replace("equals='landscape'", "regex='.'")
        .replace("selection='unique'", "selection='all'")
        + "\n[[window_rules]]\nmatch=[{field='title',regex='.'}]\ndisplay='wide'\npanel=1\n";
    let plan = source.parse::<RuleSet>().unwrap().resolve(&observations());
    assert!(plan.placements.is_empty());
    assert!(!plan.diagnostics.is_empty());
}
#[test]
fn unique_selection_counts_candidates_before_earlier_rules_claim_them() {
    let mut obs = observations();
    let mut second = obs.windows[0].clone();
    second.id = WindowId(2);
    second.attributes.insert("title".into(), text("other"));
    obs.windows.push(second);
    let source = config("{field='title',equals='other'}")
        + "\n[[window_rules]]\nselection='unique'\nmatch=[{field='application.identifier',equals='com.apple.Safari'}]\ndisplay='wide'\npanel=3\n";
    let plan = source.parse::<RuleSet>().unwrap().resolve(&obs);
    assert_eq!(plan.placements.len(), 1);
    assert_eq!(plan.placements[0].window, WindowId(2));
}
#[test]
fn the_documented_rule_file_is_valid() {
    let doc = include_str!("../../../../docs/spec/rules.md");
    let example = doc
        .split("```toml\n")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    assert!(example.parse::<RuleSet>().is_ok());
}

#[test]
fn display_bindings_are_independent_of_layout_precedence() {
    let source = "version=1\n[[display_rules]]\nname='layout'\nmatch=[{field='name',equals='Wide'}]\nlayout='first'\n[[display_rules]]\nname='alias'\nmatch=[{field='name',equals='Wide'}]\nlayout='second'\n[[window_rules]]\nmatch=[{field='title',regex='.'}]\ndisplay='alias'\npanel=1";
    let plan = source.parse::<RuleSet>().unwrap().resolve(&observations());
    assert_eq!(plan.layouts.len(), 1);
    assert_eq!(plan.layouts[0].layout, "first");
    assert_eq!(plan.placements[0].display, DisplayId(1));
}

#[test]
fn empty_strings_boolean_metadata_and_numbers_are_typed_values() {
    let mut obs = observations();
    obs.windows[0].attributes.insert("title".into(), text(""));
    obs.windows[0].attributes.insert(
        "metadata.macos.minimized".into(),
        AttributeValue::Bool(false),
    );
    let rules: RuleSet =
        config("{field='title',equals=''},{field='metadata.macos.minimized',equals=false}")
            .parse()
            .unwrap();
    assert_eq!(rules.resolve(&obs).placements.len(), 1);
    assert!(
        config("{field='metadata.macos.minimized',equals=0}")
            .parse::<RuleSet>()
            .is_err()
    );
}

#[test]
fn selectors_names_keys_and_comparison_operands_are_fully_validated() {
    for source in [
        config("{field='title',regex='x'}")
            .replace("match=[{field='title',regex='x'}]", "match=[]"),
        config("{field='title',equals='x',unexpected=true}"),
        config("{field='metadata..name',equals='x'}"),
        config("{field='size.width',range=[1,2,3]}"),
        config("{field='size.width',equals=nan}"),
        config("{field='size.width',range=[0,inf]}"),
        config(r"{field='title',regex='(x)\1'}"),
        config("{field='title',regex='x'}").replace("panel=2", "panel=0"),
        config("{field='title',regex='x'}")
            + "\n[[display_rules]]\nname='wide'\nmatch=[{field='name',equals='Wide'}]",
    ] {
        assert!(source.parse::<RuleSet>().is_err(), "{source}");
    }
}
