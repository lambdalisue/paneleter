use paneleter_core::Request;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    Ping,
    Quit,
    OpenSettings,
    Window(Request),
    ApplyRules,
    SaveSnapshot(String),
    RestoreSnapshot(String),
}

pub use paneleter_core::snapshot_name;
impl FromStr for Operation {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        match text.split_whitespace().collect::<Vec<_>>().as_slice() {
            ["ping"] => Ok(Self::Ping),
            ["quit"] => Ok(Self::Quit),
            ["settings"] => Ok(Self::OpenSettings),
            ["rules", "apply"] => Ok(Self::ApplyRules),
            ["snapshot", "save", name] => {
                snapshot_name(name)?;
                Ok(Self::SaveSnapshot((*name).into()))
            }
            ["snapshot", "restore", name] => {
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
mod no_extra_commands_tests {
    use super::*;
    #[test]
    fn snapshots_and_handwritten_rules_keep_their_separate_commands() {
        assert!("rules capture work".parse::<Operation>().is_err());
        assert!("rules apply --snapshot work".parse::<Operation>().is_err());
    }
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;
    #[test]
    fn health_and_graceful_shutdown_are_explicit_daemon_operations() {
        assert_eq!("ping".parse::<Operation>(), Ok(Operation::Ping));
        assert_eq!("quit".parse::<Operation>(), Ok(Operation::Quit));
        assert_eq!("settings".parse::<Operation>(), Ok(Operation::OpenSettings));
    }
}
