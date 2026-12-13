use super::*;

fn identity(number: u32, title: &str) -> WindowIdentity {
    WindowIdentity {
        app: "Editor".into(),
        bundle_id: Some("example.editor".into()),
        pid: 42,
        number: Some(number),
        title: title.into(),
    }
}

#[test]
fn daemon_restarts_match_window_ids_even_after_titles_change() {
    let old = identity(10, "old");
    let live = vec![(WindowId(5), identity(10, "new"))];
    assert_eq!(match_windows(&[old], &live), vec![(0, WindowId(5))]);
}

#[test]
fn reopened_apps_use_titles_only_when_the_match_is_unique() {
    let mut reopened = identity(30, "document");
    reopened.pid = 99;
    assert_eq!(
        match_windows(
            &[identity(10, "document")],
            &[(WindowId(8), reopened.clone())]
        ),
        vec![(0, WindowId(8))]
    );
    assert!(
        match_windows(
            &[identity(10, "document")],
            &[(WindowId(8), reopened.clone()), (WindowId(9), reopened)]
        )
        .is_empty()
    );
}

#[test]
fn duplicate_saved_titles_do_not_claim_a_single_replacement_window() {
    let mut live = identity(30, "document");
    live.pid = 99;
    assert!(
        match_windows(
            &[identity(10, "document"), identity(11, "document")],
            &[(WindowId(8), live)]
        )
        .is_empty()
    );
}

#[test]
fn a_window_is_never_restored_twice() {
    let old = identity(10, "document");
    assert_eq!(
        match_windows(&[old.clone(), old.clone()], &[(WindowId(1), old)]).len(),
        1
    );
}

#[test]
fn rules_require_all_match_fields_and_use_the_first_match() {
    let rules: RulesFile = r#"
[[rules]]
app = "Editor"
title_contains = "doc"
display = "Main"
panel = 2
[[rules]]
app = "Editor"
display = "Main"
panel = 1
"#
    .parse()
    .unwrap();
    let panel = |title| {
        let matches = rules.assignments(&[(WindowId(1), identity(1, title))]);
        rules.rules[matches[0].0].panel
    };
    assert_eq!(panel("document"), 2);
    assert_eq!(panel("other"), 1);
}

#[test]
fn a_misspelled_or_empty_selector_cannot_match_every_window() {
    for text in [
        "[[rules]]\napp_name='Editor'\ndisplay='Main'\npanel=1",
        "[[rules]]\ndisplay='Main'\npanel=1",
        "[[rules]]\napp='Editor'\ndisplay='Main'\npanel=0",
    ] {
        assert!(text.parse::<RulesFile>().is_err());
    }
}

#[test]
fn unsupported_snapshot_versions_are_rejected() {
    assert!(r#"{"version":99,"displays":[],"windows":[]}"#.parse::<Snapshot>().is_err());
}

#[test]
fn handwritten_rules_can_use_the_same_precise_identity_as_a_snapshot() {
    let rules: RulesFile = r#"
[[rules]]
display = "Main"
panel = 2
[rules.identity]
app = "Editor"
pid = 42
number = 10
title = "document"
"#
    .parse()
    .unwrap();
    let live = vec![
        (WindowId(1), identity(10, "changed title")),
        (WindowId(2), identity(11, "other")),
    ];
    assert_eq!(rules.assignments(&live), vec![(0, WindowId(1))]);
}

#[test]
fn old_snapshots_upgrade_into_serializable_rule_sets() {
    let text = r#"{"version":1,"displays":[{"name":"Main","layout":"two"}],"windows":[{"identity":{"app":"Editor","bundle_id":null,"pid":42,"number":10,"title":"document"},"display":"Main","space":10,"panel":2,"raised":4,"placed":3,"restore":null}]}"#;
    let rules: RulesFile = text.parse().unwrap();
    assert!(rules.rules[0].identity.is_some());
    assert_eq!(rules.rules[0].space, Some(10));
    let encoded = rules.to_json().unwrap();
    assert!(!encoded.contains("\"windows\""));
    assert_eq!(encoded.parse::<RulesFile>().unwrap(), rules);
}
