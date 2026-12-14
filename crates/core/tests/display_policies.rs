use paneleter_core::*;
fn info(w: i32, h: i32) -> DisplayInfo {
    DisplayInfo {
        id: DisplayId(1),
        name: "Desk".into(),
        bounds: Rect { x: 0, y: 0, w, h },
        frame: Rect {
            x: 0,
            y: 24,
            w,
            h: h - 24,
        },
        space: SpaceId(1),
    }
}
fn active(state: &State) -> String {
    state.snapshot(&[]).displays[0].layout.clone()
}
#[test]
fn standard_families_use_full_bounds_and_preserve_valid_manual_choices() {
    let mut state = State::new("gap=0".parse().unwrap());
    state.handle(Event::DisplaysChanged(vec![info(1600, 900)]));
    assert_eq!(active(&state), "standard");
    state.handle(Event::WindowOpened {
        window: WindowId(1),
        space: SpaceId(1),
    });
    state.handle(Event::WindowFocused {
        window: WindowId(1),
    });
    state.handle(Event::Request(Request::LayoutNext));
    assert_eq!(active(&state), "standard-left");
    state.handle(Event::DisplaysChanged(vec![info(1600, 900)]));
    assert_eq!(active(&state), "standard-left");
    state.handle(Event::DisplaysChanged(vec![info(2400, 1000)]));
    assert_eq!(active(&state), "wide");
    state.handle(Event::Request(Request::LayoutNext));
    assert_eq!(active(&state), "wide-center");
    state.handle(Event::DisplaysChanged(vec![info(1000, 1800)]));
    assert_eq!(active(&state), "portrait");
}
#[test]
fn a_personal_policy_claims_the_whole_family_before_fallbacks() {
    let mut state = State::new("".parse().unwrap());
    state.handle(Event::DisplaysChanged(vec![info(2400, 1000)]));
    let rules: RulesFile = r#"version=1
[[display_rules]]
name="desk"
match=[{field="name",equals="Desk"},{field="aspect_ratio",at_least=2}]
layouts=["standard-right","standard"]
"#
    .parse()
    .unwrap();
    let observations = state.rule_observations(&[]);
    state
        .configure_display_rules(&rules, &observations)
        .unwrap();
    assert_eq!(active(&state), "standard-right");
    let invalid: RulesFile = r#"version=1
[[display_rules]]
name="desk"
match=[{field="name",equals="Desk"}]
layouts=["missing"]
"#
    .parse()
    .unwrap();
    assert!(
        state
            .configure_display_rules(&invalid, &observations)
            .is_err()
    );
    assert_eq!(active(&state), "standard-right");
}
#[test]
fn each_display_reports_its_layout_and_the_layouts_it_can_switch_to() {
    let mut state = State::new("gap=0".parse().unwrap());
    state.handle(Event::DisplaysChanged(vec![info(2400, 1000)]));
    assert_eq!(
        state.display_layouts(),
        vec![DisplayLayouts {
            display: DisplayId(1),
            name: "Desk".into(),
            layout: Some("wide".into()),
            family: vec!["wide".into(), "wide-center".into()],
        }]
    );
}
