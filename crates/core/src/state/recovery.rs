use super::*;
use crate::{
    AttributeValue, Attributes, ObservedDisplay, ObservedWindow, RecoveryOutcome, RuleDiagnostic,
    RuleObservations, RulesFile, SavedDisplay, SavedFrame, SavedWindow, Snapshot, WindowIdentity,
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
                    identifier: None,
                })
            })
            .collect();
        let mut windows: Vec<_> = self
            .windows
            .iter()
            .filter_map(|(id, window)| {
                let panel = window.panel? + 1;
                let (screen, _) = self.layout_of_space(window.space)?;
                Some(SavedWindow {
                    identity: identities.iter().find(|(key, _)| key == id)?.1.clone(),
                    display: screen.name.clone(),
                    display_identifier: None,
                    space: window.space.0,
                    panel,
                    raised: window.raised,
                    placed: window.placed,
                    restore: window.restore.map(|r| SavedFrame {
                        space: r.space.0,
                        frame: r.frame,
                    }),
                })
            })
            .collect();
        windows.sort_by_key(|w| w.placed);
        Snapshot {
            version: 3,
            displays,
            windows,
        }
    }
    pub fn snapshot_observed(
        &self,
        identities: &[(WindowId, WindowIdentity)],
        observations: &RuleObservations,
    ) -> Snapshot {
        let mut snapshot = self.snapshot(identities);
        let identifier = |id| {
            observations
                .displays
                .iter()
                .find(|d| d.id == id)
                .and_then(|d| d.attributes.get("identifier"))
                .and_then(|value| {
                    if let AttributeValue::String(value) = value {
                        Some(value.clone())
                    } else {
                        None
                    }
                })
        };
        for (saved, (id, _)) in snapshot
            .displays
            .iter_mut()
            .zip(self.screens.iter().filter(|(_, s)| s.layout.is_some()))
        {
            saved.identifier = identifier(*id);
        }
        for saved in &mut snapshot.windows {
            if let Some((id, _)) = identities
                .iter()
                .find(|(_, identity)| *identity == saved.identity)
                && let Some(display) = self.windows.get(id).and_then(|w| self.spaces.get(&w.space))
            {
                saved.display_identifier = identifier(*display);
            }
        }
        snapshot
    }
    /// Convenience for pure callers; native callers supply unrounded full bounds.
    pub fn rule_observations(&self, identities: &[(WindowId, WindowIdentity)]) -> RuleObservations {
        let displays = self
            .screens
            .iter()
            .map(|(id, s)| {
                let mut attributes = Attributes::from([
                    ("name".into(), AttributeValue::String(s.name.clone())),
                    (
                        "identifier".into(),
                        AttributeValue::String(id.0.to_string()),
                    ),
                ]);
                for (key, value) in [
                    ("position.x", s.frame.x),
                    ("position.y", s.frame.y),
                    ("size.width", s.frame.w),
                    ("size.height", s.frame.h),
                    ("work_area.position.x", s.frame.x),
                    ("work_area.position.y", s.frame.y),
                    ("work_area.size.width", s.frame.w),
                    ("work_area.size.height", s.frame.h),
                ] {
                    attributes.insert(key.into(), AttributeValue::Number(value.into()));
                }
                ObservedDisplay::new(*id, attributes)
            })
            .collect();
        let windows = identities
            .iter()
            .filter_map(|(id, identity)| {
                let known = self.windows.get(id)?;
                let mut attributes = identity.attributes();
                if let Some(frame) = known.frame {
                    for (key, value) in [
                        ("position.x", frame.x),
                        ("position.y", frame.y),
                        ("size.width", frame.w),
                        ("size.height", frame.h),
                    ] {
                        attributes.insert(key.into(), AttributeValue::Number(value.into()));
                    }
                }
                Some(ObservedWindow {
                    id: *id,
                    attributes,
                })
            })
            .collect();
        RuleObservations { displays, windows }
    }
    pub fn restore_snapshot(
        &mut self,
        snapshot: &Snapshot,
        identities: &[(WindowId, WindowIdentity)],
    ) -> RecoveryOutcome {
        self.apply_rules(&snapshot.to_rules(), identities)
    }
    pub fn apply_rules(
        &mut self,
        rules: &RulesFile,
        identities: &[(WindowId, WindowIdentity)],
    ) -> RecoveryOutcome {
        self.apply_rules_observed(rules, &self.rule_observations(identities))
    }
    pub fn apply_rules_observed(
        &mut self,
        rules: &RulesFile,
        observations: &RuleObservations,
    ) -> RecoveryOutcome {
        // Resolve against one frozen observation before any layout can resize a window.
        let plan = rules.resolve(observations);
        let mut outcome = RecoveryOutcome {
            diagnostics: plan.diagnostics,
            ..RecoveryOutcome::default()
        };
        let previous = self.screens.clone();
        let mut dirty = BTreeSet::new();
        let mut blocked = BTreeSet::new();
        for action in plan.layouts {
            let allowed = self.screens.get(&action.display).is_some_and(|screen| {
                self.file
                    .display(&screen.name)
                    .is_some_and(|entry| entry.layouts.contains(&action.layout))
            });
            if allowed {
                self.screens
                    .get_mut(&action.display)
                    .expect("matched screen")
                    .layout = Some(action.layout);
                dirty.extend(
                    self.spaces
                        .iter()
                        .filter(|(_, id)| **id == action.display)
                        .map(|(space, _)| *space),
                );
                outcome.layouts_applied += 1;
            } else {
                blocked.insert(action.display);
                outcome.diagnostics.push(RuleDiagnostic {
                    rule: action.rule,
                    reason: "layout is unavailable or not allowed for the display".into(),
                });
            }
        }
        self.remap_windows(&self.file.clone(), &previous);
        for action in plan.placements {
            if !self.windows.contains_key(&action.window) {
                outcome.diagnostics.push(RuleDiagnostic {
                    rule: action.rule,
                    reason: "window is no longer managed".into(),
                });
                continue;
            }
            if action
                .captured
                .space
                .is_some_and(|space| space != self.windows[&action.window].space.0)
            {
                outcome.diagnostics.push(RuleDiagnostic {
                    rule: action.rule,
                    reason: "window is no longer on the captured Space".into(),
                });
                continue;
            }
            let destination = self
                .screens
                .get(&action.display)
                .filter(|_| !blocked.contains(&action.display))
                .and_then(|screen| {
                    screen
                        .layout
                        .as_ref()
                        .and_then(|name| self.file.layouts.get(name))
                        .filter(|layout| action.panel > 0 && action.panel <= layout.panels.len())
                        .map(|_| {
                            action
                                .captured
                                .space
                                .map(SpaceId)
                                .filter(|space| self.spaces.get(space) == Some(&action.display))
                                .unwrap_or(screen.space)
                        })
                });
            let Some(space) = destination else {
                outcome.diagnostics.push(RuleDiagnostic {
                    rule: action.rule,
                    reason: "destination display, layout, or panel is unavailable".into(),
                });
                continue;
            };
            dirty.insert(self.windows[&action.window].space);
            dirty.insert(space);
            self.put(action.window, space, action.panel - 1);
            let window = self.windows.get_mut(&action.window).expect("known window");
            if let Some(value) = action.captured.raised {
                window.raised = value;
                self.clock = self.clock.max(value);
            }
            if let Some(value) = action.captured.placed {
                window.placed = value;
                self.clock = self.clock.max(value);
            }
            if let Some(saved) = action.captured.restore {
                window.restore = Some(Restore {
                    space: if self.spaces.contains_key(&SpaceId(saved.space)) {
                        SpaceId(saved.space)
                    } else {
                        space
                    },
                    frame: saved.frame,
                });
            }
            self.frames.remove(&action.window);
            outcome.applied += 1;
        }
        outcome.skipped = outcome.diagnostics.len();
        outcome.effects = dirty
            .into_iter()
            .flat_map(|space| self.lay_out(space))
            .map(|(window, frame)| Effect::SetFrame { window, frame })
            .collect();
        outcome
    }
}
