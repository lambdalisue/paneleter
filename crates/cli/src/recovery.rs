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
            Operation::Window(request) => self.session.borrow_mut().request(request),
            Operation::ApplyRules => {
                let path = self
                    .rules
                    .as_ref()
                    .ok_or("no rules file: set HOME or pass --rules")?;
                let rules: RulesFile = std::fs::read_to_string(path)
                    .map_err(|error| format!("{}: {error}", path.display()))?
                    .parse()?;
                let (applied, skipped) = self.session.borrow_mut().apply_rules(&rules);
                tracing::info!(applied, skipped, "applied placement rules");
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
        let (applied, skipped) = self.session.borrow_mut().restore_snapshot(snapshot);
        tracing::info!(name, applied, skipped, "restored snapshot");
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
