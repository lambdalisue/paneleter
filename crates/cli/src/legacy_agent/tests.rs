use super::*;

#[test]
fn login_preference_parsing_preserves_enabled_and_disabled_states() {
    for (value, expected) in [
        ("enabled", true),
        ("false", true),
        ("disabled", false),
        ("true", false),
    ] {
        assert_eq!(
            parse_enabled(&format!(
                "disabled services = {{\n\"{LABEL}\" => {value}\n}}\n"
            ))
            .unwrap(),
            expected
        );
    }
    assert!(parse_enabled("disabled services = {}\n").unwrap());
    assert!(parse_enabled(&format!("\"{LABEL}\" => unknown\n")).is_err());
}

#[test]
fn only_an_agent_written_by_paneleter_is_retired() {
    assert_eq!(assess(None), Assessment::Absent);
    assert_eq!(
        assess(Some(&format!("<!-- {MARKER} -->\n<plist/>"))),
        Assessment::Managed
    );
    assert_eq!(assess(Some("<plist/>")), Assessment::Foreign);
}
