use paneleter_settings::{
    Binding, Comparison, Condition, DisplayRule, Selection, TomlFile, WindowRule,
};

#[test]
fn a_changed_value_keeps_comments_and_other_entries() {
    let mut file =
        TomlFile::parse("# mine\nindicators = true # keep\nrestore = \"latest\"\n").unwrap();
    file.set(&["indicators"], false);
    assert_eq!(
        file.text(),
        "# mine\nindicators = false # keep\nrestore = \"latest\"\n"
    );
}

#[test]
fn a_value_in_a_missing_table_creates_the_table() {
    let mut file = TomlFile::parse("indicators = true\n").unwrap();
    file.set(&["borders", "opacity"], 0.5);
    assert_eq!(
        file.text(),
        "indicators = true\n\n[borders]\nopacity = 0.5\n"
    );
    assert_eq!(file.float(&["borders", "opacity"]), Some(0.5));
}

#[test]
fn removing_a_value_falls_back_to_the_default() {
    let mut file = TomlFile::parse("indicators = false\nrestore = \"none\"\n").unwrap();
    file.remove(&["restore"]);
    assert_eq!(file.text(), "indicators = false\n");
    assert_eq!(file.string(&["restore"]), None);
}

#[test]
fn an_invalid_file_is_not_taken() {
    assert!(TomlFile::parse("indicators = \n").is_err());
}

#[test]
fn a_shortcut_is_recorded_for_one_command_alone() {
    let mut file = TomlFile::parse(
        "[bindings]\n# focus\n\"mod-h\" = \"focus left\"\n\"mod-j\" = \"focus down\"\n",
    )
    .unwrap();
    file.bind("focus left", Some("mod-y"));
    assert_eq!(
        file.bindings(),
        vec![
            Binding::new("mod-j", "focus down"),
            Binding::new("mod-y", "focus left"),
        ]
    );
    assert!(file.text().contains("# focus"));
}

#[test]
fn a_shortcut_taken_from_another_command_leaves_that_one_unbound() {
    let mut file =
        TomlFile::parse("[bindings]\n\"mod-h\" = \"focus left\"\n\"mod-j\" = \"focus down\"\n")
            .unwrap();
    file.bind("focus down", Some("mod-h"));
    assert_eq!(file.bindings(), vec![Binding::new("mod-h", "focus down")]);
}

#[test]
fn clearing_a_shortcut_removes_every_key_bound_to_the_command() {
    let mut file = TomlFile::parse(
        "[bindings]\n\"mod-h\" = \"focus left\"\n\"mod-left\" = \"focus left\"\n\"mod-j\" = \"focus down\"\n",
    )
    .unwrap();
    file.bind("focus left", None);
    assert_eq!(file.bindings(), vec![Binding::new("mod-j", "focus down")]);
}

const RULES: &str = r#"version = 1

# my desk
[[display_rules]]
name = "desk"
selection = "unique"
match = [
  { field = "name", equals = "DELL U4025QW" },
  { field = "aspect_ratio", at_least = 2 },
]
layouts = ["wide", "wide-center"]
layout = "wide"

[[window_rules]]
name = "slack"
match = [{ field = "title", regex = "^Huddle" }, { field = "size.width", range = [0, 900] }]
display = "desk"
panel = 2
"#;

fn desk() -> DisplayRule {
    DisplayRule {
        name: "desk".into(),
        selection: Selection::Unique,
        conditions: vec![
            Condition::new("name", Comparison::Equals("DELL U4025QW".into())),
            Condition::new("aspect_ratio", Comparison::AtLeast(2.)),
        ],
        layouts: vec!["wide".into(), "wide-center".into()],
        layout: Some("wide".into()),
    }
}

#[test]
fn rules_read_every_comparison_of_the_format() {
    let file = TomlFile::parse(RULES).unwrap();
    assert_eq!(file.display_rules(), vec![desk()]);
    assert_eq!(
        file.window_rules(),
        vec![WindowRule {
            name: "slack".into(),
            selection: Selection::All,
            conditions: vec![
                Condition::new("title", Comparison::Regex("^Huddle".into())),
                Condition::new("size.width", Comparison::Range(0., 900.)),
            ],
            display: "desk".into(),
            panel: 2,
        }]
    );
}

#[test]
fn a_rule_written_back_unchanged_leaves_the_file_as_it_was() {
    let mut file = TomlFile::parse(RULES).unwrap();
    file.set_display_rule(0, &desk());
    assert_eq!(file.text(), RULES);
}

#[test]
fn an_edited_rule_is_written_in_the_rule_format() {
    let mut file = TomlFile::parse(RULES).unwrap();
    let mut rule = desk();
    rule.conditions[1] = Condition::new("aspect_ratio", Comparison::Near(1.78, 0.05));
    rule.selection = Selection::All;
    rule.layout = None;
    file.set_display_rule(0, &rule);
    let parsed: paneleter_core::RulesFile = file.text().parse().unwrap();
    assert_eq!(parsed.display_rules.len(), 1);
    assert_eq!(file.display_rules(), vec![rule]);
    assert!(file.text().contains("# my desk"));
}

#[test]
fn rules_are_added_removed_and_reordered() {
    let mut file = TomlFile::parse("version = 1\n").unwrap();
    let mut side = desk();
    side.name = "side".into();
    file.add_display_rule(&desk());
    file.add_display_rule(&side);
    file.move_display_rule(1, 0);
    let names: Vec<_> = file
        .display_rules()
        .into_iter()
        .map(|rule| rule.name)
        .collect();
    assert_eq!(names, ["side", "desk"]);
    file.remove_display_rule(0);
    assert_eq!(file.display_rules(), vec![desk()]);
    let parsed: paneleter_core::RulesFile = file.text().parse().unwrap();
    assert_eq!(parsed.display_rules.len(), 1);
}

#[test]
fn a_rule_shows_what_it_matches_now() {
    use paneleter_core::AttributeValue;
    let attributes: paneleter_core::Attributes = [
        (
            "name".to_string(),
            AttributeValue::String("DELL U4025QW".into()),
        ),
        ("aspect_ratio".to_string(), AttributeValue::Number(2.4)),
    ]
    .into();
    assert!(desk().conditions.iter().all(|c| c.matches(&attributes)));
    let narrow = Condition::new("aspect_ratio", Comparison::Range(1., 2.));
    assert!(!narrow.matches(&attributes));
    let broken = Condition::new("name", Comparison::Regex("(".into()));
    assert!(!broken.matches(&attributes));
}

#[test]
fn layout_weights_and_aliases_are_written_as_numbers_and_tables() {
    let mut file = TomlFile::parse("[layouts.work]\ncolumns = [2, 1]\nrows = [1]\n").unwrap();
    file.set_numbers(&["layouts", "work", "rows"], &[1., 1.5]);
    file.set(&["layouts", "work", "aliases", "main"], 1);
    assert_eq!(file.keys(&["layouts"]), ["work"]);
    assert_eq!(
        file.numbers(&["layouts", "work", "columns"]),
        Some(vec![2., 1.])
    );
    assert_eq!(
        file.numbers(&["layouts", "work", "rows"]),
        Some(vec![1., 1.5])
    );
    let layouts: paneleter_core::LayoutFile = file.text().parse().unwrap();
    assert_eq!(layouts.layouts["work"].panels.len(), 4);
}
