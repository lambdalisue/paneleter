use paneleter_core::Request;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    Window(Request),
    ApplyRules,
    SaveSnapshot(String),
    RestoreSnapshot(String),
}

pub fn snapshot_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 128
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    {
        return Err("snapshot names use 1-128 ASCII letters, digits, `_`, or `-`".into());
    }
    Ok(())
}
impl FromStr for Operation {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        match text.split_whitespace().collect::<Vec<_>>().as_slice() {
            ["rules", "apply"] => Ok(Self::ApplyRules),
            ["snapshot", "save", name] | ["rules", "capture", name] => {
                snapshot_name(name)?;
                Ok(Self::SaveSnapshot((*name).into()))
            }
            ["snapshot", "restore", name] | ["rules", "apply", "--snapshot", name] => {
                snapshot_name(name)?;
                Ok(Self::RestoreSnapshot((*name).into()))
            }
            _ => text
                .parse()
                .map(Self::Window)
                .map_err(|error: paneleter_core::Problem| error.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_cannot_escape_the_snapshot_directory() {
        for name in ["../latest", "/tmp/test", "", ".", "two words"] {
            assert!(snapshot_name(name).is_err());
        }
        assert!(snapshot_name("work-2026_12").is_ok());
    }
    #[test]
    fn recovery_commands_are_checked_before_sending() {
        assert_eq!(
            "snapshot save work".parse(),
            Ok(Operation::SaveSnapshot("work".into()))
        );
        assert!("snapshot save ../work".parse::<Operation>().is_err());
        assert_eq!("rules apply".parse(), Ok(Operation::ApplyRules));
    }
}

#[cfg(test)]
mod unified_rules_tests {
    use super::*;
    #[test]
    fn captured_rules_use_the_same_commands_as_saved_snapshots() {
        assert_eq!(
            "rules capture work".parse::<Operation>(),
            "snapshot save work".parse()
        );
        assert_eq!(
            "rules apply --snapshot work".parse::<Operation>(),
            "snapshot restore work".parse()
        );
    }
}
