use super::*;
use crate::{DisplayId, ObservedDisplay, ObservedWindow, RuleObservations, WindowId};
fn identity(number: Option<u32>, title: &str) -> WindowIdentity {
    WindowIdentity {
        app: "Editor".into(),
        bundle_id: Some("example.editor".into()),
        pid: 42,
        number,
        title: title.into(),
    }
}
fn snapshot() -> Snapshot {
    Snapshot {
        version: 3,
        displays: vec![SavedDisplay {
            name: "Main".into(),
            layout: "two".into(),
            identifier: None,
        }],
        windows: vec![SavedWindow {
            identity: identity(Some(10), "document"),
            display: "Main".into(),
            display_identifier: None,
            space: 10,
            panel: 2,
            raised: 4,
            placed: 3,
            restore: None,
        }],
    }
}
fn observations(live: Vec<(WindowId, WindowIdentity)>) -> RuleObservations {
    RuleObservations {
        displays: vec![ObservedDisplay::new(
            DisplayId(1),
            Attributes::from([("name".into(), AttributeValue::String("Main".into()))]),
        )],
        windows: live
            .into_iter()
            .map(|(id, identity)| ObservedWindow {
                id,
                attributes: identity.attributes(),
            })
            .collect(),
    }
}
#[test]
fn snapshot_identity_does_not_require_an_unchanged_title() {
    let plan = snapshot().to_rules().resolve(&observations(vec![(
        WindowId(5),
        identity(Some(10), "changed"),
    )]));
    assert_eq!(plan.placements.len(), 1);
}
#[test]
fn strict_capture_does_not_implicitly_relax_a_missing_native_identity() {
    let mut reopened = identity(Some(30), "document");
    reopened.pid = 99;
    assert!(
        snapshot()
            .to_rules()
            .resolve(&observations(vec![(WindowId(5), reopened)]))
            .placements
            .is_empty()
    );
}
#[test]
fn title_selection_is_unique_when_a_native_id_is_unavailable() {
    let mut snapshot = snapshot();
    snapshot.windows[0].identity.number = None;
    let obs = observations(vec![
        (WindowId(1), identity(None, "document")),
        (WindowId(2), identity(None, "document")),
    ]);
    assert!(snapshot.to_rules().resolve(&obs).placements.is_empty());
}
#[test]
fn legacy_rules_keep_first_match_and_all_field_matching() {
    let rules:RulesFile="[[rules]]\napp='Editor'\ntitle_contains='doc'\ndisplay='Main'\npanel=2\n[[rules]]\napp='Editor'\ndisplay='Main'\npanel=1".parse().unwrap();
    let plan = rules.resolve(&observations(vec![
        (WindowId(1), identity(Some(10), "document")),
        (WindowId(2), identity(Some(11), "other")),
    ]));
    assert_eq!(
        plan.placements.iter().map(|a| a.panel).collect::<Vec<_>>(),
        [2, 1]
    );
}
#[test]
fn invalid_legacy_selectors_cannot_select_every_window() {
    for text in [
        "[[rules]]\napp_name='Editor'\ndisplay='Main'\npanel=1",
        "[[rules]]\ndisplay='Main'\npanel=1",
        "[[rules]]\napp='Editor'\ndisplay='Main'\npanel=0",
    ] {
        assert!(text.parse::<RulesFile>().is_err());
    }
}
#[test]
fn snapshot_storage_stays_separate_but_normalizes_to_ordinary_rules() {
    let snapshot = snapshot();
    let restored: Snapshot = snapshot.to_json().unwrap().parse().unwrap();
    assert_eq!(restored, snapshot);
    assert_eq!(restored.to_rules().window_rules[0].captured.space, Some(10));
}
#[test]
fn experimental_version_two_snapshots_are_read_compatibly() {
    let text = r#"{"version":2,"displays":[{"name":"Main","layout":"two"}],"rules":[{"identity":{"app":"Editor","bundle_id":null,"pid":42,"number":10,"title":"doc"},"display":"Main","space":10,"panel":2,"raised":4,"placed":3}]}"#;
    let restored: Snapshot = text.parse().unwrap();
    assert_eq!(restored.version, 3);
    assert_eq!(restored.windows[0].panel, 2);
}
#[test]
fn unsupported_snapshot_versions_are_rejected() {
    assert!(r#"{"version":99,"displays":[],"windows":[]}"#.parse::<Snapshot>().is_err());
}

#[test]
fn undiscovered_windows_survive_saving_until_they_are_observed() {
    let saved = snapshot();
    let pending = saved.unobserved(&observations(vec![]));
    assert_eq!(pending.windows, saved.windows);
    let mut current = Snapshot {
        version: 3,
        displays: vec![],
        windows: vec![],
    };
    pending.merge_into(&mut current);
    assert_eq!(current, saved);
    let observed = observations(vec![(WindowId(5), identity(Some(10), "new title"))]);
    assert!(pending.unobserved(&observed).windows.is_empty());
}

#[test]
fn pending_records_do_not_replace_current_placements_or_display_layouts() {
    let saved = snapshot();
    let mut current = saved.clone();
    current.displays[0].layout = "new-layout".into();
    current.windows[0].panel = 1;
    current.windows[0].identity.title = "changed".into();
    let expected = current.clone();
    saved.merge_into(&mut current);
    assert_eq!(current, expected);
}
