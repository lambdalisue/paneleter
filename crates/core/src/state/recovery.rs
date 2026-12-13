use super::*;
use crate::{
    RecoveryOutcome, RulesFile, SavedDisplay, SavedFrame, SavedWindow, Snapshot, WindowIdentity,
    match_windows,
};

impl State {
    pub fn snapshot(&self, identities: &[(WindowId, WindowIdentity)]) -> Snapshot {
        let displays = self
            .screens
            .values()
            .filter_map(|screen| {
                Some(SavedDisplay {
                    name: screen.name.clone(),
                    layout: screen.layout.clone()?,
                })
            })
            .collect();
        let mut windows: Vec<_> = self
            .windows
            .iter()
            .filter_map(|(id, window)| {
                let panel = window.panel? + 1;
                let (screen, _) = self.layout_of_space(window.space)?;
                let identity = identities.iter().find(|(key, _)| key == id)?.1.clone();
                Some(SavedWindow {
                    identity,
                    display: screen.name.clone(),
                    space: window.space.0,
                    panel,
                    raised: window.raised,
                    placed: window.placed,
                    restore: window.restore.map(|restore| SavedFrame {
                        space: restore.space.0,
                        frame: restore.frame,
                    }),
                })
            })
            .collect();
        windows.sort_by_key(|window| window.placed);
        Snapshot {
            version: 1,
            displays,
            windows,
        }
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: &Snapshot,
        identities: &[(WindowId, WindowIdentity)],
    ) -> RecoveryOutcome {
        let mut dirty = BTreeSet::new();
        let mut valid = BTreeSet::new();
        for saved in &snapshot.displays {
            let matches: Vec<_> = self
                .screens
                .iter()
                .filter(|(_, screen)| screen.name == saved.name)
                .map(|(id, _)| *id)
                .collect();
            if let [display] = matches.as_slice()
                && self
                    .file
                    .display(&saved.name)
                    .is_some_and(|entry| entry.layouts.contains(&saved.layout))
            {
                let screen = self.screens.get_mut(display).expect("matched screen");
                screen.layout = Some(saved.layout.clone());
                valid.insert(saved.name.clone());
                dirty.extend(
                    self.spaces
                        .iter()
                        .filter(|(_, id)| **id == *display)
                        .map(|(space, _)| *space),
                );
            }
        }
        // Restoring a display replaces its assignment set. Later additions
        // are released in place rather than left with stale panel indices.
        for (id, window) in &mut self.windows {
            if self
                .spaces
                .get(&window.space)
                .and_then(|display| self.screens.get(display))
                .is_some_and(|screen| valid.contains(&screen.name))
            {
                window.panel = None;
                window.restore = None;
                self.frames.remove(id);
            }
        }
        let saved_identities: Vec<_> = snapshot
            .windows
            .iter()
            .map(|saved| saved.identity.clone())
            .collect();
        let matched = match_windows(&saved_identities, identities);
        let mut outcome = RecoveryOutcome::default();
        for (index, id) in matched {
            let saved = &snapshot.windows[index];
            if !valid.contains(&saved.display) {
                continue;
            }
            let Some((display, screen)) = self
                .screens
                .iter()
                .find(|(_, screen)| screen.name == saved.display)
            else {
                continue;
            };
            let Some(layout) = screen
                .layout
                .as_ref()
                .and_then(|name| self.file.layouts.get(name))
            else {
                continue;
            };
            if saved.panel == 0
                || saved.panel > layout.panels.len()
                || !self.windows.contains_key(&id)
            {
                continue;
            }
            let saved_space = SpaceId(saved.space);
            let space = if self.spaces.get(&saved_space) == Some(display) {
                saved_space
            } else {
                screen.space
            };
            dirty.insert(self.windows[&id].space);
            dirty.insert(space);
            self.put(id, space, saved.panel - 1);
            let window = self.windows.get_mut(&id).expect("known window");
            window.raised = saved.raised;
            window.placed = saved.placed;
            window.restore = saved.restore.as_ref().map(|restore| Restore {
                space: if self.spaces.contains_key(&SpaceId(restore.space)) {
                    SpaceId(restore.space)
                } else {
                    space
                },
                frame: restore.frame,
            });
            self.clock = self.clock.max(saved.raised).max(saved.placed);
            self.frames.remove(&id);
            outcome.applied += 1;
        }
        outcome.skipped = snapshot.windows.len() - outcome.applied;
        outcome.effects = self.recovery_layout(dirty);
        outcome
    }

    pub fn apply_rules(
        &mut self,
        rules: &RulesFile,
        identities: &[(WindowId, WindowIdentity)],
    ) -> RecoveryOutcome {
        let mut dirty = BTreeSet::new();
        let mut outcome = RecoveryOutcome::default();
        for (id, identity) in identities {
            if !self.windows.contains_key(id) {
                continue;
            }
            let Some(rule) = rules.destination(identity) else {
                continue;
            };
            let matches: Vec<_> = self
                .screens
                .iter()
                .filter(|(_, screen)| screen.name == rule.display)
                .collect();
            let destination = if let [(_, screen)] = matches.as_slice() {
                screen
                    .layout
                    .as_ref()
                    .and_then(|name| self.file.layouts.get(name))
                    .filter(|layout| rule.panel > 0 && rule.panel <= layout.panels.len())
                    .map(|_| screen.space)
            } else {
                None
            };
            let Some(space) = destination else {
                outcome.skipped += 1;
                continue;
            };
            dirty.insert(self.windows[id].space);
            dirty.insert(space);
            self.put(*id, space, rule.panel - 1);
            outcome.applied += 1;
        }
        outcome.effects = self.recovery_layout(dirty);
        outcome
    }

    fn recovery_layout(&mut self, dirty: BTreeSet<SpaceId>) -> Vec<Effect> {
        dirty
            .into_iter()
            .flat_map(|space| self.lay_out(space))
            .map(|(window, frame)| Effect::SetFrame { window, frame })
            .collect()
    }
}
