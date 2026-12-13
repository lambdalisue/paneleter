use super::*;
use crate::{
    DisplayRule, PlacementRule, RecoveryOutcome, RulesFile, SavedFrame, Snapshot, WindowIdentity,
};

impl State {
    /// Capture the current arrangement as ordinary rules with precise selectors.
    pub fn snapshot(&self, identities: &[(WindowId, WindowIdentity)]) -> Snapshot {
        let displays = self
            .screens
            .values()
            .filter_map(|screen| {
                Some(DisplayRule {
                    name: screen.name.clone(),
                    layout: screen.layout.clone()?,
                })
            })
            .collect();
        let mut rules: Vec<_> = self
            .windows
            .iter()
            .filter_map(|(id, window)| {
                let panel = window.panel? + 1;
                let (screen, _) = self.layout_of_space(window.space)?;
                let identity = identities.iter().find(|(key, _)| key == id)?.1.clone();
                Some(PlacementRule {
                    identity: Some(identity),
                    display: screen.name.clone(),
                    panel,
                    space: Some(window.space.0),
                    raised: Some(window.raised),
                    placed: Some(window.placed),
                    restore: window.restore.map(|restore| SavedFrame {
                        space: restore.space.0,
                        frame: restore.frame,
                    }),
                    ..PlacementRule::default()
                })
            })
            .collect();
        rules.sort_by_key(|rule| rule.placed);
        RulesFile {
            displays,
            rules,
            ..RulesFile::default()
        }
    }

    /// Compatibility entry point: captured and handwritten rules apply identically.
    pub fn restore_snapshot(
        &mut self,
        snapshot: &Snapshot,
        identities: &[(WindowId, WindowIdentity)],
    ) -> RecoveryOutcome {
        self.apply_rules(snapshot, identities)
    }

    pub fn apply_rules(
        &mut self,
        rules: &RulesFile,
        identities: &[(WindowId, WindowIdentity)],
    ) -> RecoveryOutcome {
        let mut dirty = BTreeSet::new();
        let mut blocked = BTreeSet::new();
        let previous = self.screens.clone();
        for display_rule in &rules.displays {
            let matches: Vec<_> = self
                .screens
                .iter()
                .filter(|(_, screen)| screen.name == display_rule.name)
                .map(|(id, _)| *id)
                .collect();
            if let [display] = matches.as_slice()
                && self
                    .file
                    .display(&display_rule.name)
                    .is_some_and(|entry| entry.layouts.contains(&display_rule.layout))
            {
                self.screens
                    .get_mut(display)
                    .expect("matched screen")
                    .layout = Some(display_rule.layout.clone());
                dirty.extend(
                    self.spaces
                        .iter()
                        .filter(|(_, id)| **id == *display)
                        .map(|(space, _)| *space),
                );
            } else {
                blocked.insert(display_rule.name.clone());
            }
        }
        // Layout rules use the same remapping as interactive layout changes;
        // windows without a matching placement rule retain their assignments.
        self.remap_windows(&self.file.clone(), &previous);
        let assignments = rules.assignments(identities);
        let matched_rules: BTreeSet<_> = assignments.iter().map(|(index, _)| *index).collect();
        let mut outcome = RecoveryOutcome {
            skipped: rules
                .rules
                .iter()
                .enumerate()
                .filter(|(index, rule)| rule.identity.is_some() && !matched_rules.contains(index))
                .count(),
            ..RecoveryOutcome::default()
        };
        for (index, id) in assignments {
            let rule = &rules.rules[index];
            if !self.windows.contains_key(&id) {
                continue;
            }
            let matches: Vec<_> = self
                .screens
                .iter()
                .filter(|(_, screen)| screen.name == rule.display)
                .collect();
            let destination = if let [(display, screen)] = matches.as_slice()
                && !blocked.contains(&rule.display)
            {
                screen
                    .layout
                    .as_ref()
                    .and_then(|name| self.file.layouts.get(name))
                    .filter(|layout| rule.panel > 0 && rule.panel <= layout.panels.len())
                    .map(|_| {
                        rule.space
                            .map(SpaceId)
                            .filter(|space| self.spaces.get(space) == Some(*display))
                            .unwrap_or(screen.space)
                    })
            } else {
                None
            };
            let Some(space) = destination else {
                outcome.skipped += 1;
                continue;
            };
            dirty.insert(self.windows[&id].space);
            dirty.insert(space);
            self.put(id, space, rule.panel - 1);
            let window = self.windows.get_mut(&id).expect("known window");
            if let Some(raised) = rule.raised {
                window.raised = raised;
                self.clock = self.clock.max(raised);
            }
            if let Some(placed) = rule.placed {
                window.placed = placed;
                self.clock = self.clock.max(placed);
            }
            if let Some(restore) = &rule.restore {
                window.restore = Some(Restore {
                    space: if self.spaces.contains_key(&SpaceId(restore.space)) {
                        SpaceId(restore.space)
                    } else {
                        space
                    },
                    frame: restore.frame,
                });
            }
            self.frames.remove(&id);
            outcome.applied += 1;
        }
        outcome.effects = dirty
            .into_iter()
            .flat_map(|space| self.lay_out(space))
            .map(|(window, frame)| Effect::SetFrame { window, frame })
            .collect();
        outcome
    }
}
