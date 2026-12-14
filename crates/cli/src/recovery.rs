use crate::{control::Operation, snapshots::SnapshotStore};
use paneleter_core::{RulesFile, Snapshot};
use paneleter_macos::Session;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

pub struct Recovery {
    pub session: Rc<RefCell<Session>>,
    pub store: SnapshotStore,
    pub rules: Option<PathBuf>,
    last_saved: Option<Snapshot>,
}
impl Recovery {
    pub fn new(
        session: Rc<RefCell<Session>>,
        store: SnapshotStore,
        rules: Option<PathBuf>,
    ) -> Self {
        Self {
            session,
            store,
            rules,
            last_saved: None,
        }
    }
    pub fn carry_out(&mut self, operation: Operation) -> Result<(), String> {
        match operation {
            Operation::Ping => {}
            Operation::OpenSettings => paneleter_settings::show(),
            Operation::Quit => {
                self.autosave()?;
                let mtm =
                    objc2::MainThreadMarker::new().ok_or("shutdown must run on the main thread")?;
                paneleter_macos::stop(mtm);
            }
            Operation::Window(request) => self.session.borrow_mut().request(request),
            Operation::ApplyRules => {
                let path = self
                    .rules
                    .as_ref()
                    .ok_or("no rules file: set HOME or pass --rules")?;
                let rules: RulesFile = std::fs::read_to_string(path)
                    .map_err(|error| format!("{}: {error}", path.display()))?
                    .parse()?;
                self.session.borrow_mut().use_display_rules(&rules)?;
                let outcome = self.session.borrow_mut().apply_rules(&rules);
                report(&path.display().to_string(), &outcome);
            }
            Operation::SaveSnapshot(name) => {
                let snapshot = self.session.borrow().snapshot();
                self.store.save(&name, &snapshot)?;
                if name == "latest" {
                    self.last_saved = Some(snapshot);
                }
                tracing::info!(%name, "saved snapshot");
            }
            Operation::RestoreSnapshot(name) => {
                let snapshot = self
                    .store
                    .load(&name)?
                    .ok_or_else(|| format!("snapshot `{name}` does not exist"))?;
                self.restore(&name, &snapshot);
            }
        }
        Ok(())
    }
    pub fn restore(&mut self, name: &str, snapshot: &Snapshot) {
        let outcome = self.session.borrow_mut().restore_snapshot(snapshot);
        report(name, &outcome);
        tracing::info!(
            name,
            applied = outcome.applied,
            skipped = outcome.skipped,
            "restored snapshot"
        );
    }
    pub fn autosave(&mut self) -> Result<(), String> {
        let snapshot = self.session.borrow().snapshot();
        if self.last_saved.as_ref() != Some(&snapshot) {
            self.store.save("latest", &snapshot)?;
            tracing::debug!(
                windows = snapshot.windows.len(),
                "autosaved latest snapshot"
            );
            self.last_saved = Some(snapshot);
        }
        Ok(())
    }
}

fn report(source: &str, outcome: &paneleter_core::RecoveryOutcome) {
    for diagnostic in &outcome.diagnostics {
        tracing::warn!(source, rule = %diagnostic.rule, reason = %diagnostic.reason, "skipped rule action");
    }
    tracing::info!(
        source,
        applied = outcome.applied,
        layouts = outcome.layouts_applied,
        skipped = outcome.skipped,
        "applied placement rules"
    );
}
