use super::*;

const SCREEN: Rect = Rect {
    x: 0,
    y: 0,
    w: 1200,
    h: 900,
};
const MAIN: DisplayId = DisplayId(1);
const SPACE: SpaceId = SpaceId(10);

// Panels 1 and 3 split the left half, panels 2 and 4 the right half, and an
// occupied panel grows down over the empty one below it.
const CONFIG: &str = r#"
gap = 0

[layouts.two]
columns = [1, 1]
rows = [1, 1]
aliases = { left = 1 }

[layouts.one]
columns = [1]
rows = [1]
"#;

// Displays named Main switch between the layouts above, and those named Side
// keep the first; any other display switches among the built-in ones.
const RULES: &str = r#"
version = 1

[[display_rules]]
name = "main"
match = [{ field = "name", equals = "Main" }]
layouts = ["two", "one"]

[[display_rules]]
name = "side"
match = [{ field = "name", equals = "Side" }]
layouts = ["two"]
"#;

fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

fn set(window: u64, frame: Rect) -> Effect {
    Effect::SetFrame {
        window: WindowId(window),
        frame,
    }
}

fn display(id: DisplayId, name: &str, space: SpaceId) -> DisplayInfo {
    DisplayInfo {
        id,
        name: name.to_owned(),
        frame: SCREEN,
        bounds: SCREEN,
        space,
    }
}

/// A display paneleter gives no layout, as it does one without an area.
fn unmanaged(id: DisplayId, space: SpaceId) -> DisplayInfo {
    DisplayInfo {
        bounds: rect(0, 0, 0, 0),
        ..display(id, "Unmanaged", space)
    }
}

/// Puts `rules` in effect for the displays now connected.
fn follow_rules(state: &mut State, rules: &str) -> Vec<Effect> {
    let rules: crate::RulesFile = rules.parse().expect("the rules should load");
    let observations = state.rule_observations(&[]);
    state
        .configure_display_rules(&rules, &observations)
        .expect("the rules should apply")
}

/// Reports `displays` and puts the display rules in effect for them again,
/// as the platform does whenever displays change.
fn connect(state: &mut State, displays: Vec<DisplayInfo>) -> Vec<Effect> {
    let mut effects = state.handle(Event::DisplaysChanged(displays));
    effects.extend(follow_rules(state, RULES));
    effects
}

fn state_with(config: &str) -> State {
    let mut state = State::new(config.parse().expect("the file should load"));
    connect(&mut state, vec![display(MAIN, "Main", SPACE)]);
    state
}

fn state() -> State {
    state_with(CONFIG)
}

/// Opens `window` on the main space and focuses it, as a user would.
fn open(state: &mut State, window: u64) -> Vec<Effect> {
    let mut effects = state.handle(Event::WindowOpened {
        window: WindowId(window),
        space: SPACE,
    });
    effects.extend(focus(state, window));
    effects
}

fn focus(state: &mut State, window: u64) -> Vec<Effect> {
    state.handle(Event::WindowFocused {
        window: WindowId(window),
    })
}

fn place(state: &mut State, panel: &str) -> Vec<Effect> {
    state.handle(Event::Request(Request::Place(panel.to_owned())))
}

/// Opens `window` and places it in `panel`, discarding the effects.
fn placed(state: &mut State, window: u64, panel: &str) {
    open(state, window);
    place(state, panel);
}

mod windows {
    use super::*;

    #[test]
    fn a_new_window_stays_where_it_opened() {
        assert_eq!(open(&mut state(), 1), []);
    }

    #[test]
    fn placing_the_focused_window_gives_it_the_panel_area() {
        let mut state = state();
        open(&mut state, 1);
        assert_eq!(place(&mut state, "1"), [set(1, rect(0, 0, 600, 900))]);
    }

    #[test]
    fn a_panel_is_found_by_its_alias() {
        let mut state = state();
        open(&mut state, 1);
        assert_eq!(place(&mut state, "left"), [set(1, rect(0, 0, 600, 900))]);
    }

    #[test]
    fn an_occupied_panel_grows_over_the_empty_one_below() {
        let mut state = state();
        open(&mut state, 1);
        assert_eq!(place(&mut state, "2"), [set(1, rect(600, 0, 600, 900))]);
    }

    #[test]
    fn filling_the_borrowed_panel_shrinks_the_borrower_back() {
        let mut state = state();
        placed(&mut state, 1, "2");
        open(&mut state, 2);
        assert_eq!(
            place(&mut state, "4"),
            [
                set(1, rect(600, 0, 600, 450)),
                set(2, rect(600, 450, 600, 450))
            ]
        );
    }

    #[test]
    fn placing_into_a_panel_the_layout_lacks_does_nothing() {
        let mut state = state();
        open(&mut state, 1);
        assert_eq!(place(&mut state, "5"), []);
        assert_eq!(place(&mut state, "right"), []);
    }

    #[test]
    fn placing_without_a_focused_window_does_nothing() {
        assert_eq!(place(&mut state(), "1"), []);
    }

    #[test]
    fn closing_a_window_lets_the_panel_above_grow_back() {
        let mut state = state();
        placed(&mut state, 1, "2");
        placed(&mut state, 2, "4");
        assert_eq!(
            state.handle(Event::WindowClosed {
                window: WindowId(2)
            }),
            [set(1, rect(600, 0, 600, 900))]
        );
    }

    #[test]
    fn a_frame_already_requested_is_not_sent_again() {
        let mut state = state();
        placed(&mut state, 1, "1");
        assert_eq!(place(&mut state, "1"), []);
    }
}

mod cascade {
    use super::*;

    #[test]
    fn a_window_placed_on_an_occupied_panel_cascades_in_front() {
        let mut state = state();
        placed(&mut state, 1, "1");
        open(&mut state, 2);
        assert_eq!(
            place(&mut state, "1"),
            [set(1, rect(0, 0, 588, 888)), set(2, rect(12, 12, 588, 888))]
        );
    }

    #[test]
    fn focusing_a_window_behind_brings_it_to_the_front_of_the_cascade() {
        let mut state = state();
        placed(&mut state, 1, "1");
        placed(&mut state, 2, "1");
        assert_eq!(
            focus(&mut state, 1),
            [set(1, rect(12, 12, 588, 888)), set(2, rect(0, 0, 588, 888))]
        );
    }

    #[test]
    fn focusing_the_front_window_moves_nothing() {
        let mut state = state();
        placed(&mut state, 1, "1");
        placed(&mut state, 2, "1");
        assert_eq!(focus(&mut state, 2), []);
    }

    fn focus_stack(state: &mut State, direction: StackDirection) -> Vec<Effect> {
        state.handle(Event::Request(Request::FocusStack(direction)))
    }

    #[test]
    fn focusing_the_next_window_of_a_stack_reorders_the_cascade_at_once() {
        let mut state = state();
        placed(&mut state, 1, "1");
        placed(&mut state, 2, "1");
        assert_eq!(
            focus_stack(&mut state, StackDirection::Next),
            [
                Effect::Focus {
                    window: WindowId(1)
                },
                set(1, rect(12, 12, 588, 888)),
                set(2, rect(0, 0, 588, 888))
            ]
        );
    }

    #[test]
    fn the_focus_reported_back_after_a_stack_request_moves_nothing_again() {
        let mut state = state();
        placed(&mut state, 1, "1");
        placed(&mut state, 2, "1");
        focus_stack(&mut state, StackDirection::Next);
        assert_eq!(focus(&mut state, 1), []);
    }
}

mod moved_by_hand {
    use super::*;

    fn moved(state: &mut State, window: u64, frame: Rect) -> Vec<Effect> {
        state.handle(Event::WindowMoved {
            window: WindowId(window),
            frame,
        })
    }

    #[test]
    fn a_window_moved_by_hand_is_released_and_the_others_regrow() {
        let mut state = state();
        placed(&mut state, 1, "2");
        placed(&mut state, 2, "4");
        assert_eq!(
            moved(&mut state, 2, rect(100, 100, 500, 400)),
            [set(1, rect(600, 0, 600, 900))]
        );
    }

    #[test]
    fn every_reported_move_counts_as_the_users_even_right_after_a_request() {
        let mut state = state();
        placed(&mut state, 1, "2");
        moved(&mut state, 1, rect(600, 0, 600, 900));
        assert_eq!(place(&mut state, "2"), [set(1, rect(600, 0, 600, 900))]);
    }

    #[test]
    fn a_released_window_can_be_placed_again() {
        let mut state = state();
        placed(&mut state, 1, "1");
        moved(&mut state, 1, rect(100, 100, 500, 400));
        assert_eq!(place(&mut state, "1"), [set(1, rect(0, 0, 600, 900))]);
    }
}

mod dragged_by_hand {
    use super::*;

    fn moved(state: &mut State, window: u64, frame: Rect) -> Vec<Effect> {
        state.handle(Event::WindowMoved {
            window: WindowId(window),
            frame,
        })
    }

    fn drag_started(state: &mut State, window: u64) -> Vec<Effect> {
        state.handle(Event::WindowDragStarted {
            window: WindowId(window),
        })
    }

    fn drag_ended(state: &mut State, window: u64) -> Vec<Effect> {
        state.handle(Event::WindowDragEnded {
            window: WindowId(window),
        })
    }

    fn panel_of(state: &State, window: u64) -> Option<usize> {
        state
            .window_statuses()
            .into_iter()
            .find(|status| status.window == WindowId(window))
            .and_then(|status| status.panel)
    }

    #[test]
    fn a_move_during_a_drag_keeps_the_panel() {
        let mut state = state();
        placed(&mut state, 1, "2");
        placed(&mut state, 2, "4");
        drag_started(&mut state, 2);
        assert_eq!(moved(&mut state, 2, rect(100, 100, 500, 400)), []);
        assert_eq!(panel_of(&state, 2), Some(4));
    }

    #[test]
    fn a_drag_that_moved_releases_the_window_when_it_ends() {
        let mut state = state();
        placed(&mut state, 1, "2");
        placed(&mut state, 2, "4");
        drag_started(&mut state, 2);
        moved(&mut state, 2, rect(100, 100, 500, 400));
        assert_eq!(drag_ended(&mut state, 2), [set(1, rect(600, 0, 600, 900))]);
        assert_eq!(panel_of(&state, 2), None);
    }

    #[test]
    fn a_drag_that_never_moved_keeps_the_panel() {
        let mut state = state();
        placed(&mut state, 1, "2");
        drag_started(&mut state, 1);
        assert_eq!(drag_ended(&mut state, 1), []);
        assert_eq!(panel_of(&state, 1), Some(2));
    }

    #[test]
    fn the_dragged_window_is_left_alone_until_the_drag_ends() {
        let mut state = state();
        placed(&mut state, 1, "2");
        placed(&mut state, 2, "4");
        drag_started(&mut state, 1);
        assert_eq!(
            state.handle(Event::WindowClosed {
                window: WindowId(2)
            }),
            []
        );
        assert_eq!(drag_ended(&mut state, 1), [set(1, rect(600, 0, 600, 900))]);
    }

    #[test]
    fn a_drag_to_another_space_takes_effect_when_it_ends() {
        let mut state = state();
        placed(&mut state, 1, "2");
        placed(&mut state, 2, "4");
        let other = SpaceId(11);
        state.handle(Event::SpaceShown {
            display: MAIN,
            space: other,
        });
        drag_started(&mut state, 2);
        moved(&mut state, 2, rect(100, 100, 500, 400));
        assert_eq!(
            state.handle(Event::WindowSpaceChanged {
                window: WindowId(2),
                space: other,
            }),
            []
        );
        assert_eq!(state.window_space(WindowId(2)), Some(SPACE));
        assert_eq!(drag_ended(&mut state, 2), [set(1, rect(600, 0, 600, 900))]);
        assert_eq!(state.window_space(WindowId(2)), Some(other));
        assert_eq!(panel_of(&state, 2), None);
    }

    #[test]
    fn a_window_closed_during_its_drag_ends_the_drag() {
        let mut state = state();
        placed(&mut state, 1, "2");
        placed(&mut state, 2, "4");
        drag_started(&mut state, 2);
        assert_eq!(
            state.handle(Event::WindowClosed {
                window: WindowId(2)
            }),
            [set(1, rect(600, 0, 600, 900))]
        );
        assert_eq!(drag_ended(&mut state, 2), []);
    }
}

mod dropped_on_a_panel {
    use super::*;

    fn area(number: usize, alias: Option<&str>, frame: Rect) -> PanelArea {
        PanelArea {
            display: MAIN,
            space: SPACE,
            number,
            alias: alias.map(str::to_owned),
            frame,
        }
    }

    fn drag(state: &mut State, window: u64, frame: Rect) {
        state.handle(Event::WindowDragStarted {
            window: WindowId(window),
        });
        state.handle(Event::WindowMoved {
            window: WindowId(window),
            frame,
        });
    }

    fn dropped(state: &mut State, window: u64, x: i32, y: i32) -> Vec<Effect> {
        state.handle(Event::WindowDropped {
            window: WindowId(window),
            point: Point { x, y },
        })
    }

    fn panel_of(state: &State, window: u64) -> Option<usize> {
        state
            .window_statuses()
            .into_iter()
            .find(|status| status.window == WindowId(window))
            .and_then(|status| status.panel)
    }

    #[test]
    fn the_base_panels_of_each_managed_display_are_listed() {
        let mut state = state();
        placed(&mut state, 1, "2");
        assert_eq!(
            state.panel_areas(),
            [
                area(1, Some("left"), rect(0, 0, 600, 450)),
                area(2, None, rect(600, 0, 600, 450)),
                area(3, None, rect(0, 450, 600, 450)),
                area(4, None, rect(600, 450, 600, 450)),
            ]
        );
    }

    #[test]
    fn an_unmanaged_display_lists_no_panels() {
        let mut state = state();
        connect(&mut state, vec![unmanaged(MAIN, SPACE)]);
        assert_eq!(state.panel_areas(), []);
    }

    #[test]
    fn only_the_display_under_a_point_lists_its_panels() {
        let side = DisplayId(2);
        let mut state = state();
        connect(
            &mut state,
            vec![
                display(MAIN, "Main", SPACE),
                DisplayInfo {
                    frame: rect(1200, 0, 1200, 900),
                    bounds: rect(1200, 0, 1200, 900),
                    ..display(side, "Main", SpaceId(20))
                },
            ],
        );
        let numbers = |point| {
            state
                .panel_areas_at(point)
                .into_iter()
                .map(|area| (area.display, area.number))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            numbers(Point { x: 100, y: 100 }),
            [(MAIN, 1), (MAIN, 2), (MAIN, 3), (MAIN, 4)]
        );
        assert_eq!(
            numbers(Point { x: 1300, y: 100 }),
            [(side, 1), (side, 2), (side, 3), (side, 4)]
        );
        assert_eq!(numbers(Point { x: 3000, y: 100 }), []);
    }

    #[test]
    fn the_panel_under_a_point_is_the_base_panel_containing_it() {
        let state = state();
        assert_eq!(
            state.panel_at(Point { x: 900, y: 600 }),
            Some(area(4, None, rect(600, 450, 600, 450)))
        );
        assert_eq!(state.panel_at(Point { x: 1300, y: 600 }), None);
    }

    #[test]
    fn a_gap_between_panels_is_no_target() {
        let config = CONFIG.replace("gap = 0", "gap = 10");
        let state = state_with(&config);
        assert_eq!(state.panel_at(Point { x: 600, y: 300 }), None);
    }

    #[test]
    fn a_drop_puts_the_window_into_the_panel_under_the_point() {
        let mut state = state();
        placed(&mut state, 1, "2");
        placed(&mut state, 2, "4");
        drag(&mut state, 2, rect(100, 100, 500, 400));
        assert_eq!(
            dropped(&mut state, 2, 300, 400),
            [set(1, rect(600, 0, 600, 900)), set(2, rect(0, 0, 600, 900)),]
        );
        assert_eq!(panel_of(&state, 2), Some(1));
    }

    #[test]
    fn a_drop_back_onto_its_own_panel_snaps_the_window_back() {
        let mut state = state();
        placed(&mut state, 1, "2");
        drag(&mut state, 1, rect(650, 50, 500, 400));
        assert_eq!(
            dropped(&mut state, 1, 900, 200),
            [set(1, rect(600, 0, 600, 900))]
        );
        assert_eq!(panel_of(&state, 1), Some(2));
    }

    #[test]
    fn a_dropped_free_window_restores_to_where_the_drag_began() {
        let mut state = state();
        open(&mut state, 1);
        state.handle(Event::WindowFrameObserved {
            window: WindowId(1),
            frame: rect(100, 100, 300, 300),
        });
        drag(&mut state, 1, rect(700, 500, 300, 300));
        dropped(&mut state, 1, 900, 600);
        assert_eq!(panel_of(&state, 1), Some(4));
        assert_eq!(
            state.handle(Event::Request(Request::TogglePlacement)),
            [set(1, rect(100, 100, 300, 300))]
        );
    }

    #[test]
    fn a_placed_window_keeps_its_original_free_frame_across_a_drop() {
        let mut state = state();
        open(&mut state, 1);
        state.handle(Event::WindowFrameObserved {
            window: WindowId(1),
            frame: rect(100, 100, 300, 300),
        });
        place(&mut state, "2");
        drag(&mut state, 1, rect(100, 500, 300, 300));
        dropped(&mut state, 1, 300, 400);
        assert_eq!(panel_of(&state, 1), Some(1));
        assert_eq!(
            state.handle(Event::Request(Request::TogglePlacement)),
            [set(1, rect(100, 100, 300, 300))]
        );
    }

    #[test]
    fn a_drop_with_no_target_ends_the_drag_as_a_manual_move() {
        let mut state = state();
        placed(&mut state, 1, "2");
        placed(&mut state, 2, "4");
        drag(&mut state, 2, rect(100, 100, 500, 400));
        assert_eq!(
            dropped(&mut state, 2, 1300, 400),
            [set(1, rect(600, 0, 600, 900))]
        );
        assert_eq!(panel_of(&state, 2), None);
    }

    #[test]
    fn a_drop_can_move_a_window_to_another_display() {
        let side = DisplayId(2);
        let side_space = SpaceId(20);
        let mut state = state();
        connect(
            &mut state,
            vec![
                display(MAIN, "Main", SPACE),
                DisplayInfo {
                    frame: rect(1200, 0, 1200, 900),
                    bounds: rect(1200, 0, 1200, 900),
                    ..display(side, "Main", side_space)
                },
            ],
        );
        placed(&mut state, 1, "2");
        drag(&mut state, 1, rect(1300, 100, 500, 400));
        assert_eq!(
            dropped(&mut state, 1, 1500, 400),
            [set(1, rect(1200, 0, 600, 900))]
        );
        assert_eq!(state.window_space(WindowId(1)), Some(side_space));
        assert_eq!(panel_of(&state, 1), Some(1));
    }
}

mod layouts {
    use super::*;

    fn layout_use(state: &mut State, name: &str) -> Vec<Effect> {
        state.handle(Event::Request(Request::LayoutUse(name.to_owned())))
    }

    #[test]
    fn layout_use_switches_the_layout_of_the_focused_display() {
        let mut state = state();
        placed(&mut state, 1, "1");
        assert_eq!(
            layout_use(&mut state, "one"),
            [set(1, rect(0, 0, 1200, 900))]
        );
    }

    #[test]
    fn a_layout_not_listed_for_the_display_is_refused() {
        let mut state = state();
        follow_rules(
            &mut state,
            &RULES.replace("[\"two\", \"one\"]", "[\"two\"]"),
        );
        placed(&mut state, 1, "1");
        assert_eq!(layout_use(&mut state, "one"), []);
    }

    #[test]
    fn shrinking_to_one_panel_keeps_all_windows_in_the_stack() {
        let mut state = state();
        placed(&mut state, 1, "1");
        placed(&mut state, 2, "2");
        let effects = layout_use(&mut state, "one");
        assert_eq!(state.windows[&WindowId(1)].panel, Some(0));
        assert_eq!(state.windows[&WindowId(2)].panel, Some(0));
        assert_eq!(effects.len(), 2);
    }

    #[test]
    fn a_reload_keeps_the_layout_in_effect_while_it_is_listed() {
        let mut state = state();
        placed(&mut state, 1, "1");
        layout_use(&mut state, "one");
        let config = CONFIG.parse().unwrap();
        assert_eq!(state.handle(Event::LayoutFileChanged(config)), []);
    }

    #[test]
    fn a_rule_change_goes_back_to_the_first_layout_when_the_one_in_effect_is_gone() {
        let mut state = state();
        placed(&mut state, 1, "1");
        layout_use(&mut state, "one");
        assert_eq!(
            follow_rules(
                &mut state,
                &RULES.replace("[\"two\", \"one\"]", "[\"two\"]")
            ),
            [set(1, rect(0, 0, 600, 900))]
        );
    }

    #[test]
    fn a_reload_applies_changed_panels() {
        let mut state = state();
        placed(&mut state, 1, "1");
        let config = CONFIG.replace("gap = 0", "gap = 10").parse().unwrap();
        assert_eq!(
            state.handle(Event::LayoutFileChanged(config)),
            [set(1, rect(10, 10, 585, 880))]
        );
    }
}

mod displays_and_spaces {
    use super::*;

    #[test]
    fn windows_on_a_display_without_a_layout_are_left_alone() {
        let mut state = state();
        connect(&mut state, vec![unmanaged(MAIN, SPACE)]);
        open(&mut state, 1);
        assert_eq!(place(&mut state, "1"), []);
    }

    #[test]
    fn each_space_fills_its_panels_independently() {
        let mut state = state();
        placed(&mut state, 1, "2");
        let other = SpaceId(11);
        state.handle(Event::SpaceShown {
            display: MAIN,
            space: other,
        });
        state.handle(Event::WindowOpened {
            window: WindowId(2),
            space: other,
        });
        focus(&mut state, 2);
        assert_eq!(place(&mut state, "4"), [set(2, rect(600, 450, 600, 450))]);
    }

    #[test]
    fn a_window_taken_to_another_space_keeps_its_panel_there() {
        let mut state = state();
        placed(&mut state, 1, "2");
        placed(&mut state, 2, "4");
        let other = SpaceId(11);
        state.handle(Event::SpaceShown {
            display: MAIN,
            space: other,
        });
        assert_eq!(
            state.handle(Event::WindowSpaceChanged {
                window: WindowId(2),
                space: other,
            }),
            [set(1, rect(600, 0, 600, 900))]
        );
    }

    #[test]
    fn a_display_that_changes_size_reflows_its_windows() {
        let mut state = state();
        placed(&mut state, 1, "1");
        let mut info = display(MAIN, "Main", SPACE);
        info.frame = rect(0, 25, 1000, 800);
        assert_eq!(
            state.handle(Event::DisplaysChanged(vec![info])),
            [set(1, rect(0, 25, 500, 800))]
        );
    }
}

mod directions {
    use super::*;

    fn request(state: &mut State, request: Request) -> Vec<Effect> {
        state.handle(Event::Request(request))
    }

    fn focused(window: u64) -> Effect {
        Effect::Focus {
            window: WindowId(window),
        }
    }

    #[test]
    fn move_sends_the_window_to_the_panel_beside() {
        let mut state = state();
        placed(&mut state, 1, "1");
        assert_eq!(
            request(&mut state, Request::Move(Direction::Right)),
            [set(1, rect(600, 0, 600, 900))]
        );
    }

    #[test]
    fn move_toward_the_edge_of_the_screen_does_nothing() {
        let mut state = state();
        placed(&mut state, 1, "1");
        assert_eq!(request(&mut state, Request::Move(Direction::Left)), []);
    }

    #[test]
    fn move_leaves_a_window_outside_the_panels_alone() {
        let mut state = state();
        open(&mut state, 1);
        assert_eq!(request(&mut state, Request::Move(Direction::Right)), []);
    }

    #[test]
    fn focus_goes_to_the_front_window_of_the_panel_beside() {
        let mut state = state();
        placed(&mut state, 2, "2");
        placed(&mut state, 3, "2");
        placed(&mut state, 1, "1");
        assert_eq!(
            request(&mut state, Request::Focus(Direction::Right)),
            [focused(3)]
        );
    }

    #[test]
    fn focus_toward_no_window_reports_nothing_to_focus() {
        let mut state = state();
        placed(&mut state, 1, "1");
        assert_eq!(
            request(&mut state, Request::Focus(Direction::Right)),
            [Effect::NothingToFocus]
        );
    }

    #[test]
    fn focus_from_a_window_outside_the_panels_reports_nothing_to_focus() {
        let mut state = state();
        placed(&mut state, 1, "2");
        open(&mut state, 2);
        assert_eq!(
            request(&mut state, Request::Focus(Direction::Right)),
            [Effect::NothingToFocus]
        );
    }

    #[test]
    fn every_focus_command_without_a_destination_reports_nothing_to_focus() {
        let mut state = state();
        placed(&mut state, 1, "1");
        for failed in [
            Request::FocusPanel("3".to_owned()),
            Request::FocusStack(StackDirection::Next),
            Request::FocusDisplay(Direction::Left),
        ] {
            assert_eq!(request(&mut state, failed), [Effect::NothingToFocus]);
        }
    }
}

mod across_displays {
    use super::*;

    const SIDE: DisplayId = DisplayId(2);
    pub(super) const SIDE_SPACE: SpaceId = SpaceId(20);

    /// The main display with a smaller one to its left.
    pub(super) fn two_displays() -> State {
        two_displays_with(display(SIDE, "Side", SIDE_SPACE))
    }

    /// The main display with one to its left that has no layout.
    pub(super) fn beside_an_unmanaged_display() -> State {
        two_displays_with(unmanaged(SIDE, SIDE_SPACE))
    }

    fn two_displays_with(mut side: DisplayInfo) -> State {
        let mut state = state();
        side.frame = rect(-1000, 0, 1000, 800);
        connect(&mut state, vec![display(MAIN, "Main", SPACE), side]);
        state
    }

    fn request(state: &mut State, request: Request) -> Vec<Effect> {
        state.handle(Event::Request(request))
    }

    #[test]
    fn move_display_enters_the_panel_on_the_near_edge_closest_to_where_the_window_was() {
        let mut state = two_displays();
        placed(&mut state, 1, "4");
        assert_eq!(
            request(&mut state, Request::MoveDisplay(Direction::Left)),
            [set(1, rect(-500, 400, 500, 400))]
        );
    }

    #[test]
    fn a_tie_on_the_near_edge_goes_to_the_upper_panel() {
        let mut state = two_displays();
        placed(&mut state, 1, "1");
        // The single panel of `one` lies level with both panels on the edge.
        request(&mut state, Request::LayoutUse("one".to_owned()));
        assert_eq!(
            request(&mut state, Request::MoveDisplay(Direction::Left)),
            [set(1, rect(-500, 0, 500, 800))]
        );
    }

    #[test]
    fn the_window_left_behind_lets_the_others_regrow() {
        let mut state = two_displays();
        placed(&mut state, 1, "2");
        placed(&mut state, 2, "4");
        assert_eq!(
            request(&mut state, Request::MoveDisplay(Direction::Left)),
            [
                set(1, rect(600, 0, 600, 900)),
                set(2, rect(-500, 400, 500, 400)),
            ]
        );
    }

    #[test]
    fn move_display_toward_no_display_does_nothing() {
        let mut state = two_displays();
        placed(&mut state, 1, "1");
        assert_eq!(
            request(&mut state, Request::MoveDisplay(Direction::Right)),
            []
        );
    }

    #[test]
    fn a_display_left_alone_is_no_destination() {
        let mut state = beside_an_unmanaged_display();
        placed(&mut state, 1, "1");
        assert_eq!(
            request(&mut state, Request::MoveDisplay(Direction::Left)),
            []
        );
    }

    #[test]
    fn focus_display_returns_to_the_window_last_focused_there() {
        let mut state = two_displays();
        state.handle(Event::WindowOpened {
            window: WindowId(5),
            space: SIDE_SPACE,
        });
        focus(&mut state, 5);
        placed(&mut state, 1, "1");
        assert_eq!(
            request(&mut state, Request::FocusDisplay(Direction::Left)),
            [Effect::Focus {
                window: WindowId(5)
            }]
        );
    }

    #[test]
    fn focus_display_without_a_window_focused_there_reports_nothing_to_focus() {
        let mut state = two_displays();
        placed(&mut state, 1, "1");
        assert_eq!(
            request(&mut state, Request::FocusDisplay(Direction::Left)),
            [Effect::NothingToFocus]
        );
    }

    #[test]
    fn focus_display_skips_a_window_that_has_since_left_that_display() {
        let mut state = two_displays();
        state.handle(Event::WindowOpened {
            window: WindowId(5),
            space: SIDE_SPACE,
        });
        focus(&mut state, 5);
        state.handle(Event::WindowSpaceChanged {
            window: WindowId(5),
            space: SPACE,
        });
        assert_eq!(
            request(&mut state, Request::FocusDisplay(Direction::Left)),
            [Effect::NothingToFocus]
        );
    }
}

mod focus_history {
    use super::across_displays::{SIDE_SPACE, two_displays};
    use super::*;

    #[test]
    fn a_focused_window_sent_to_another_display_is_the_one_focus_returns_to_there() {
        let mut state = two_displays();
        state.handle(Event::WindowOpened {
            window: WindowId(5),
            space: SIDE_SPACE,
        });
        focus(&mut state, 5);
        placed(&mut state, 1, "1");
        state.handle(Event::Request(Request::MoveDisplay(Direction::Left)));
        open(&mut state, 2);
        assert_eq!(
            state.handle(Event::Request(Request::FocusDisplay(Direction::Left))),
            [Effect::Focus {
                window: WindowId(1)
            }]
        );
    }

    #[test]
    fn a_focused_window_the_system_moves_to_another_display_is_the_one_focus_returns_to_there() {
        let mut state = two_displays();
        state.handle(Event::WindowOpened {
            window: WindowId(5),
            space: SIDE_SPACE,
        });
        focus(&mut state, 5);
        open(&mut state, 1);
        state.handle(Event::WindowSpaceChanged {
            window: WindowId(1),
            space: SIDE_SPACE,
        });
        open(&mut state, 2);
        assert_eq!(
            state.handle(Event::Request(Request::FocusDisplay(Direction::Left))),
            [Effect::Focus {
                window: WindowId(1)
            }]
        );
    }
}

mod unmanaged_focus {
    use super::*;

    #[test]
    fn a_command_does_nothing_once_focus_has_moved_to_a_window_paneleter_does_not_manage() {
        let mut state = state();
        placed(&mut state, 1, "1");
        state.handle(Event::UnmanagedFocused);
        assert_eq!(place(&mut state, "2"), []);
    }

    #[test]
    fn focusing_a_managed_window_again_brings_commands_back() {
        let mut state = state();
        placed(&mut state, 1, "1");
        state.handle(Event::UnmanagedFocused);
        focus(&mut state, 1);
        assert_eq!(place(&mut state, "2"), [set(1, rect(600, 0, 600, 900))]);
    }
}

mod hotkeys {
    use super::*;

    fn bind(state: &mut State, file: &str) {
        state.handle(Event::HotkeyFileChanged(
            file.parse().expect("the file should load"),
        ));
    }

    fn press(state: &mut State, hotkey: &str) -> Vec<Effect> {
        state.handle(Event::HotkeyPressed(
            hotkey.parse().expect("the hotkey should parse"),
        ))
    }

    #[test]
    fn a_pressed_hotkey_runs_the_command_bound_to_it() {
        let mut state = state();
        open(&mut state, 1);
        focus(&mut state, 1);
        bind(&mut state, "[bindings]\n\"cmd-alt-2\" = \"place 2\"");
        assert_eq!(
            press(&mut state, "cmd-alt-2"),
            [set(1, rect(600, 0, 600, 900))]
        );
    }

    #[test]
    fn a_hotkey_bound_to_nothing_does_nothing() {
        let mut state = state();
        open(&mut state, 1);
        focus(&mut state, 1);
        bind(&mut state, "[bindings]\n\"cmd-alt-2\" = \"place 2\"");
        assert_eq!(press(&mut state, "cmd-alt-3"), []);
    }

    #[test]
    fn no_hotkey_does_anything_before_a_hotkey_file_is_given() {
        let mut state = state();
        open(&mut state, 1);
        focus(&mut state, 1);
        assert_eq!(press(&mut state, "cmd-alt-2"), []);
    }

    #[test]
    fn a_new_hotkey_file_replaces_the_bindings() {
        let mut state = state();
        open(&mut state, 1);
        focus(&mut state, 1);
        bind(&mut state, "[bindings]\n\"cmd-alt-2\" = \"place 2\"");
        bind(&mut state, "[bindings]\n\"cmd-alt-3\" = \"place 2\"");
        assert_eq!(press(&mut state, "cmd-alt-2"), []);
        assert_ne!(press(&mut state, "cmd-alt-3"), []);
    }
}

mod direct_panel_focus {
    use super::*;

    fn request(state: &mut State, panel: &str) -> Vec<Effect> {
        state.handle(Event::Request(
            format!("focus panel {panel}").parse().unwrap(),
        ))
    }

    #[test]
    fn focuses_the_front_window_by_panel_number_or_alias() {
        let mut state = state();
        placed(&mut state, 1, "left");
        placed(&mut state, 2, "left");
        placed(&mut state, 3, "2");
        for panel in ["1", "left"] {
            assert_eq!(
                request(&mut state, panel),
                [Effect::Focus {
                    window: WindowId(2)
                }]
            );
        }
        focus(&mut state, 1);
        assert_eq!(
            request(&mut state, "left"),
            [Effect::Focus {
                window: WindowId(1)
            }]
        );
    }

    #[test]
    fn an_unplaced_window_can_focus_a_panel_on_its_display() {
        let mut state = state();
        placed(&mut state, 1, "1");
        open(&mut state, 2);
        assert_eq!(
            request(&mut state, "1"),
            [Effect::Focus {
                window: WindowId(1)
            }]
        );
    }

    #[test]
    fn empty_unknown_and_out_of_range_panels_report_nothing_to_focus() {
        let mut state = state();
        placed(&mut state, 1, "1");
        for panel in ["2", "missing", "0", "5"] {
            assert_eq!(request(&mut state, panel), [Effect::NothingToFocus]);
        }
    }

    #[test]
    fn without_a_managed_focus_nothing_is_focused() {
        let mut state = state();
        placed(&mut state, 1, "1");
        state.handle(Event::UnmanagedFocused);
        assert_eq!(request(&mut state, "1"), [Effect::NothingToFocus]);
    }

    #[test]
    fn focus_stays_on_the_current_space_and_display() {
        let mut state = state();
        placed(&mut state, 1, "1");
        connect(
            &mut state,
            vec![
                display(MAIN, "Main", SPACE),
                display(DisplayId(2), "Main", SpaceId(20)),
            ],
        );
        state.handle(Event::WindowSpaceChanged {
            window: WindowId(1),
            space: SpaceId(20),
        });
        open(&mut state, 2);
        assert_eq!(request(&mut state, "1"), [Effect::NothingToFocus]);
        state.handle(Event::WindowSpaceChanged {
            window: WindowId(1),
            space: SPACE,
        });
        state.handle(Event::SpaceShown {
            display: MAIN,
            space: SpaceId(11),
        });
        state.handle(Event::WindowSpaceChanged {
            window: WindowId(2),
            space: SpaceId(11),
        });
        assert_eq!(request(&mut state, "1"), [Effect::NothingToFocus]);
    }
}

mod layout_cycling {
    use super::*;

    fn next(state: &mut State) -> Vec<Effect> {
        state.handle(Event::Request("layout next".parse().unwrap()))
    }

    #[test]
    fn cycles_in_display_order_and_wraps_to_the_first_layout() {
        let mut state = state();
        placed(&mut state, 1, "1");
        assert_eq!(next(&mut state), [set(1, SCREEN)]);
        assert_eq!(state.screens[&MAIN].layout.as_deref(), Some("one"));
        assert_eq!(next(&mut state), [set(1, rect(0, 0, 600, 900))]);
        assert_eq!(state.screens[&MAIN].layout.as_deref(), Some("two"));
    }

    #[test]
    fn changes_only_the_focused_display_even_when_the_window_is_unplaced() {
        let mut state = state();
        connect(
            &mut state,
            vec![
                display(MAIN, "Main", SPACE),
                display(DisplayId(2), "Main", SpaceId(20)),
            ],
        );
        open(&mut state, 1);
        assert!(next(&mut state).is_empty());
        assert_eq!(state.screens[&MAIN].layout.as_deref(), Some("one"));
        assert_eq!(state.screens[&DisplayId(2)].layout.as_deref(), Some("two"));
    }

    #[test]
    fn a_single_layout_does_not_move_windows() {
        let mut state = state();
        follow_rules(
            &mut state,
            &RULES.replace("[\"two\", \"one\"]", "[\"two\"]"),
        );
        placed(&mut state, 1, "1");
        assert!(next(&mut state).is_empty());
        assert_eq!(state.screens[&MAIN].layout.as_deref(), Some("two"));
    }

    #[test]
    fn without_a_managed_focus_or_layout_nothing_changes() {
        let mut state = state();
        assert!(next(&mut state).is_empty());
        open(&mut state, 1);
        state.handle(Event::UnmanagedFocused);
        assert!(next(&mut state).is_empty());
        connect(&mut state, vec![unmanaged(MAIN, SPACE)]);
        focus(&mut state, 1);
        assert!(next(&mut state).is_empty());
        assert_eq!(state.screens[&MAIN].layout, None);
    }
}

mod stack_focus {
    use super::*;

    fn step(state: &mut State, direction: &str) -> Vec<Effect> {
        state.handle(Event::Request(
            format!("focus stack {direction}").parse().unwrap(),
        ))
    }

    fn visit(state: &mut State, direction: &str, expected: u64) {
        assert_eq!(
            step(state, direction).first(),
            Some(&Effect::Focus {
                window: WindowId(expected)
            })
        );
        // The platform reports focus after carrying out the effect.
        focus(state, expected);
    }

    #[test]
    fn next_and_previous_visit_every_window_in_placement_order_and_wrap() {
        let mut state = state();
        for id in [9, 3, 7] {
            placed(&mut state, id, "1");
        }
        for id in [9, 3, 7, 9] {
            visit(&mut state, "next", id);
        }
        for id in [7, 3, 9, 7] {
            visit(&mut state, "previous", id);
        }
    }

    #[test]
    fn a_closed_window_is_skipped() {
        let mut state = state();
        for id in [1, 2, 3] {
            placed(&mut state, id, "1");
        }
        state.handle(Event::WindowClosed {
            window: WindowId(2),
        });
        visit(&mut state, "next", 1);
        visit(&mut state, "next", 3);
    }

    #[test]
    fn other_panels_and_spaces_are_never_visited() {
        let mut state = state();
        placed(&mut state, 1, "1");
        placed(&mut state, 2, "1");
        placed(&mut state, 3, "2");
        placed(&mut state, 4, "1");
        state.handle(Event::WindowSpaceChanged {
            window: WindowId(4),
            space: SpaceId(99),
        });
        focus(&mut state, 2);
        visit(&mut state, "next", 1);
        visit(&mut state, "previous", 2);
    }

    #[test]
    fn a_single_window_unplaced_window_or_missing_focus_reports_nothing_to_focus() {
        let mut state = state();
        assert_eq!(step(&mut state, "next"), [Effect::NothingToFocus]);
        placed(&mut state, 1, "1");
        for direction in ["next", "previous"] {
            assert_eq!(step(&mut state, direction), [Effect::NothingToFocus]);
        }
        open(&mut state, 2);
        assert_eq!(step(&mut state, "next"), [Effect::NothingToFocus]);
        state.handle(Event::UnmanagedFocused);
        assert_eq!(step(&mut state, "previous"), [Effect::NothingToFocus]);
    }

    #[test]
    fn placing_a_window_again_moves_it_to_the_end_of_the_cycle() {
        let mut state = state();
        for id in [1, 2, 3] {
            placed(&mut state, id, "1");
        }
        focus(&mut state, 1);
        place(&mut state, "1");
        visit(&mut state, "next", 2);
        visit(&mut state, "next", 3);
        visit(&mut state, "next", 1);
    }
}

mod free_window_placement {
    use super::*;

    fn free_at(state: &mut State, frame: Rect) {
        open(state, 1);
        state.handle(Event::WindowMoved {
            window: WindowId(1),
            frame,
        });
    }

    #[test]
    fn an_unplaced_window_moves_from_the_panel_containing_its_center() {
        let mut state = state();
        free_at(&mut state, rect(650, 550, 200, 200));
        let effects = state.handle(Event::Request(Request::Move(Direction::Up)));
        assert_eq!(effects, [set(1, rect(600, 0, 600, 900))]);
        assert_eq!(state.windows[&WindowId(1)].panel, Some(1));
    }

    #[test]
    fn a_free_window_at_the_screen_edge_stays_free_without_a_neighbor() {
        let mut state = state();
        free_at(&mut state, rect(650, 550, 200, 200));
        assert!(
            state
                .handle(Event::Request(Request::Move(Direction::Right)))
                .is_empty()
        );
        assert_eq!(state.windows[&WindowId(1)].panel, None);
    }

    #[test]
    fn place_here_uses_the_latest_center_after_a_manual_move() {
        let mut state = state();
        placed(&mut state, 1, "1");
        state.handle(Event::WindowMoved {
            window: WindowId(1),
            frame: rect(650, 550, 200, 200),
        });
        assert_eq!(
            state.handle(Event::Request("place --center".parse().unwrap())),
            [set(1, rect(600, 450, 600, 450))]
        );
        assert_eq!(state.windows[&WindowId(1)].panel, Some(3));
    }

    #[test]
    fn placement_without_geometry_or_focus_does_nothing() {
        let mut state = state();
        let request = "place --center".parse::<Request>().unwrap();
        assert!(state.handle(Event::Request(request.clone())).is_empty());
        open(&mut state, 1);
        assert!(state.handle(Event::Request(request)).is_empty());
    }

    #[test]
    fn assigned_windows_keep_their_panel_as_the_movement_origin() {
        let mut state = state();
        placed(&mut state, 1, "2");
        // Panel 2 borrows panel 4, so its visible center is in the bottom half.
        assert_eq!(
            state.handle(Event::Request(Request::Move(Direction::Down))),
            [set(1, rect(600, 450, 600, 450))]
        );
    }
}

#[test]
fn an_initial_observed_frame_enables_center_placement_without_a_manual_move() {
    let mut state = state();
    open(&mut state, 1);
    state.handle(Event::WindowFrameObserved {
        window: WindowId(1),
        frame: rect(650, 550, 200, 200),
    });
    assert_eq!(
        state.handle(Event::Request(Request::PlaceAtCenter)),
        [set(1, rect(600, 450, 600, 450))]
    );
    state.handle(Event::WindowFrameObserved {
        window: WindowId(1),
        frame: rect(600, 450, 600, 450),
    });
    assert_eq!(state.windows[&WindowId(1)].panel, Some(3));
}

mod layout_remapping {
    use super::*;

    const DAILY: &str = r#"
gap = { outer = 20, inner = 16 }
stack = { offset = 12, depth = 4 }
navigation = { focus_cross_display = true, move_cross_display = false }

[layouts.wide-3x2]
columns = [1, 1, 1]
rows = [1, 1]
aliases = { insert = 1, home = 2, pageup = 3, delete = 4, end = 5, pagedown = 6 }

[layouts.wide-3x2-center]
columns = [1, 2, 1]
rows = [1, 1]
aliases = { insert = 1, home = 2, pageup = 3, delete = 4, end = 5, pagedown = 6 }

[layouts.wide-2x2]
columns = [1, 1]
rows = [1, 1]
aliases = { insert = 1, pageup = 2, delete = 3, pagedown = 4 }

[layouts.portrait-1x3]
columns = [1]
rows = [1, 1, 1]

[layouts.portrait-1x2]
columns = [1]
rows = [1, 1]
"#;

    const DAILY_RULES: &str = r#"
version = 1

[[display_rules]]
name = "wide"
match = [{ field = "name", equals = "DELL U4025QW" }]
layouts = ["wide-3x2", "wide-3x2-center", "wide-2x2"]

[[display_rules]]
name = "portrait"
match = [{ field = "name", equals = "DELL S2725QS" }]
layouts = ["portrait-1x3", "portrait-1x2"]
"#;

    fn daily() -> State {
        let mut state = State::new(DAILY.parse().unwrap());
        state.handle(Event::DisplaysChanged(vec![display(
            MAIN,
            "DELL U4025QW",
            SPACE,
        )]));
        follow_rules(&mut state, DAILY_RULES);
        state
    }

    fn filled() -> State {
        let mut state = daily();
        for id in 1..=6 {
            placed(&mut state, id, &id.to_string());
        }
        state
    }

    fn mapping(state: &State) -> Vec<Option<usize>> {
        (1..=6)
            .map(|id| state.windows[&WindowId(id)].panel.map(|panel| panel + 1))
            .collect()
    }

    #[test]
    fn shrinking_three_by_two_maps_panels_as_requested() {
        let mut state = filled();
        let effects = state.handle(Event::Request(Request::LayoutUse("wide-2x2".into())));
        assert_eq!(
            mapping(&state),
            [Some(1), Some(1), Some(2), Some(3), Some(4), Some(4)]
        );
        assert_eq!(
            effects
                .iter()
                .filter(|effect| matches!(effect, Effect::SetFrame { .. }))
                .count(),
            6
        );
    }

    #[test]
    fn the_center_wide_layout_uses_the_same_shrinking_mapping() {
        let mut state = filled();
        state.handle(Event::Request(Request::LayoutUse("wide-3x2-center".into())));
        assert_eq!(
            mapping(&state),
            [Some(1), Some(2), Some(3), Some(4), Some(5), Some(6)]
        );
        state.handle(Event::Request(Request::LayoutUse("wide-2x2".into())));
        assert_eq!(
            mapping(&state),
            [Some(1), Some(1), Some(2), Some(3), Some(4), Some(4)]
        );
    }

    #[test]
    fn cycling_and_changing_the_display_rule_also_keep_every_assigned_window_in_a_panel() {
        for rule_change in [false, true] {
            let mut state = filled();
            open(&mut state, 7);
            if rule_change {
                let changed = DAILY_RULES.replace(
                    "layouts = [\"wide-3x2\", \"wide-3x2-center\", \"wide-2x2\"]",
                    "layouts = [\"wide-2x2\"]",
                );
                assert_ne!(changed, DAILY_RULES);
                follow_rules(&mut state, &changed);
            } else {
                state.handle(Event::Request(Request::LayoutNext));
                state.handle(Event::Request(Request::LayoutNext));
            }
            assert_eq!(
                mapping(&state),
                [Some(1), Some(1), Some(2), Some(3), Some(4), Some(4)]
            );
            assert_eq!(state.windows[&WindowId(7)].panel, None);
        }
    }

    #[test]
    fn unequal_stacks_stay_together_and_break_ties_by_window_count() {
        let mut state = filled();
        placed(&mut state, 7, "1");
        placed(&mut state, 8, "1");
        state.handle(Event::Request(Request::LayoutUse("wide-2x2".into())));
        assert_eq!(
            mapping(&state),
            [Some(1), Some(2), Some(2), Some(3), Some(4), Some(4)]
        );
        for id in [1, 7, 8] {
            assert_eq!(state.windows[&WindowId(id)].panel, Some(0));
        }
    }

    #[test]
    fn returning_to_a_layout_restores_the_panels_windows_had_there() {
        let mut state = filled();
        state.handle(Event::Request(Request::LayoutUse("wide-2x2".into())));
        state.handle(Event::Request(Request::LayoutUse("wide-3x2".into())));
        assert_eq!(
            mapping(&state),
            [Some(1), Some(2), Some(3), Some(4), Some(5), Some(6)]
        );
    }

    #[test]
    fn a_cycle_through_the_family_restores_the_first_layout() {
        let mut state = filled();
        for _ in 0..3 {
            state.handle(Event::Request(Request::LayoutNext));
        }
        assert_eq!(
            mapping(&state),
            [Some(1), Some(2), Some(3), Some(4), Some(5), Some(6)]
        );
    }

    #[test]
    fn a_window_placed_in_between_is_not_restored() {
        let mut state = filled();
        state.handle(Event::Request(Request::LayoutUse("wide-2x2".into())));
        focus(&mut state, 1);
        place(&mut state, "4");
        state.handle(Event::Request(Request::LayoutUse("wide-3x2".into())));
        assert_eq!(
            mapping(&state),
            [Some(6), Some(2), Some(3), Some(4), Some(5), Some(6)]
        );
    }

    #[test]
    fn a_window_opened_in_between_takes_the_usual_mapping() {
        let mut state = filled();
        state.handle(Event::Request(Request::LayoutUse("wide-2x2".into())));
        placed(&mut state, 7, "2");
        state.handle(Event::Request(Request::LayoutUse("wide-3x2".into())));
        assert_eq!(
            mapping(&state),
            [Some(1), Some(2), Some(3), Some(4), Some(5), Some(6)]
        );
        assert_eq!(state.windows[&WindowId(7)].panel, Some(2));
    }

    #[test]
    fn a_window_placed_away_and_back_in_between_is_not_restored() {
        let mut state = filled();
        state.handle(Event::Request(Request::LayoutUse("wide-2x2".into())));
        focus(&mut state, 2);
        place(&mut state, "4");
        place(&mut state, "1");
        state.handle(Event::Request(Request::LayoutUse("wide-3x2".into())));
        assert_ne!(state.windows[&WindowId(2)].panel, Some(1));
    }

    #[test]
    fn shrinking_a_layout_that_is_not_in_use_forgets_panels_remembered_there() {
        let mut state = filled();
        state.handle(Event::Request(Request::LayoutUse("wide-2x2".into())));
        let shrunk = DAILY.replace(
            "[layouts.wide-3x2]\ncolumns = [1, 1, 1]\nrows = [1, 1]\naliases = { insert = 1, home = 2, pageup = 3, delete = 4, end = 5, pagedown = 6 }",
            "[layouts.wide-3x2]\ncolumns = [1]\nrows = [1]",
        );
        assert_ne!(shrunk, DAILY);
        state.handle(Event::LayoutFileChanged(shrunk.parse().unwrap()));
        state.handle(Event::Request(Request::LayoutUse("wide-3x2".into())));
        assert!(mapping(&state).iter().all(|panel| *panel == Some(1)));
    }

    #[test]
    fn a_layout_change_does_not_remap_windows_on_another_display() {
        let mut state = filled();
        state.handle(Event::DisplaysChanged(vec![
            display(MAIN, "DELL U4025QW", SPACE),
            display(DisplayId(2), "DELL S2725QS", SpaceId(20)),
        ]));
        follow_rules(&mut state, DAILY_RULES);
        open(&mut state, 7);
        state.handle(Event::WindowSpaceChanged {
            window: WindowId(7),
            space: SpaceId(20),
        });
        place(&mut state, "3");
        focus(&mut state, 6);
        state.handle(Event::Request(Request::LayoutUse("wide-2x2".into())));
        assert_eq!(state.windows[&WindowId(7)].panel, Some(2));
    }
}

#[test]
fn focus_moves_from_a_free_windows_inferred_panel_and_skips_empty_panels() {
    let mut state = state();
    placed(&mut state, 1, "1");
    open(&mut state, 2);
    state.handle(Event::WindowFrameObserved {
        window: WindowId(2),
        frame: rect(650, 550, 200, 200),
    });
    assert_eq!(
        state.handle(Event::Request(Request::Focus(Direction::Left))),
        [Effect::Focus {
            window: WindowId(1)
        }]
    );
    assert_eq!(state.windows[&WindowId(2)].panel, None);
    assert_eq!(
        state.handle(Event::Request(Request::Focus(Direction::Right))),
        [Effect::NothingToFocus]
    );
}

mod placement_toggle {
    use super::*;

    fn toggle(state: &mut State) -> Vec<Effect> {
        state.handle(Event::Request("toggle".parse().unwrap()))
    }

    fn free(state: &mut State, id: u64, frame: Rect) {
        open(state, id);
        state.handle(Event::WindowFrameObserved {
            window: WindowId(id),
            frame,
        });
    }

    #[test]
    fn places_a_free_window_and_restores_its_original_frame() {
        let mut state = state();
        let original = rect(650, 550, 200, 200);
        free(&mut state, 1, original);
        assert_eq!(toggle(&mut state), [set(1, rect(600, 450, 600, 450))]);
        state.handle(Event::WindowFrameObserved {
            window: WindowId(1),
            frame: rect(600, 450, 600, 450),
        });
        assert_eq!(toggle(&mut state), [set(1, original)]);
        assert_eq!(state.windows[&WindowId(1)].panel, None);
        assert_eq!(toggle(&mut state), [set(1, rect(600, 450, 600, 450))]);
    }

    #[test]
    fn direct_placement_and_panel_or_layout_moves_keep_the_first_free_frame() {
        let mut state = state();
        let original = rect(100, 100, 300, 400);
        free(&mut state, 1, original);
        place(&mut state, "2");
        state.handle(Event::WindowFrameObserved {
            window: WindowId(1),
            frame: rect(600, 0, 600, 900),
        });
        state.handle(Event::Request(Request::Move(Direction::Down)));
        state.handle(Event::Request(Request::LayoutUse("one".into())));
        assert_eq!(toggle(&mut state), [set(1, original)]);
        assert_eq!(state.windows[&WindowId(1)].panel, None);
    }

    #[test]
    fn manual_release_and_replacement_capture_a_new_restore_frame() {
        let mut state = state();
        free(&mut state, 1, rect(100, 100, 300, 400));
        place(&mut state, "2");
        let moved = rect(700, 600, 300, 250);
        state.handle(Event::WindowMoved {
            window: WindowId(1),
            frame: moved,
        });
        place(&mut state, "1");
        assert_eq!(toggle(&mut state), [set(1, moved)]);
    }

    #[test]
    fn restoring_a_window_reflows_the_remaining_stack() {
        let mut state = state();
        free(&mut state, 1, rect(100, 100, 300, 400));
        place(&mut state, "1");
        free(&mut state, 2, rect(200, 200, 300, 400));
        place(&mut state, "1");
        assert_eq!(
            toggle(&mut state),
            [
                set(1, rect(0, 0, 600, 900)),
                set(2, rect(200, 200, 300, 400))
            ]
        );
    }
}

#[test]
fn directional_focus_also_infers_unplaced_target_windows() {
    let mut state = state();
    for (id, frame) in [(1, rect(100, 100, 200, 200)), (2, rect(700, 100, 200, 200))] {
        open(&mut state, id);
        state.handle(Event::WindowFrameObserved {
            window: WindowId(id),
            frame,
        });
    }
    assert_eq!(
        state.handle(Event::Request(Request::Focus(Direction::Left))),
        [Effect::Focus {
            window: WindowId(1)
        }]
    );
    focus(&mut state, 1);
    assert_eq!(
        state.handle(Event::Request(Request::Focus(Direction::Right))),
        [Effect::Focus {
            window: WindowId(2)
        }]
    );
    assert_eq!(state.windows[&WindowId(1)].panel, None);
    assert_eq!(state.windows[&WindowId(2)].panel, None);
}

mod navigation_crossing {
    use super::across_displays::{SIDE_SPACE, beside_an_unmanaged_display, two_displays};
    use super::*;

    fn side_window(state: &mut State, id: u64) {
        state.handle(Event::WindowOpened {
            window: WindowId(id),
            space: SIDE_SPACE,
        });
        state.handle(Event::WindowFrameObserved {
            window: WindowId(id),
            frame: rect(-900, 100, 200, 200),
        });
    }

    #[test]
    fn directional_focus_crosses_by_default_even_before_the_other_display_was_focused() {
        let mut state = two_displays();
        side_window(&mut state, 2);
        placed(&mut state, 1, "1");
        assert_eq!(
            state.handle(Event::Request(Request::Focus(Direction::Left))),
            [Effect::Focus {
                window: WindowId(2)
            }]
        );
    }

    #[test]
    fn default_window_movement_stops_at_the_display_edge() {
        let mut state = two_displays();
        placed(&mut state, 1, "1");
        assert!(
            state
                .handle(Event::Request(Request::Move(Direction::Left)))
                .is_empty()
        );
        assert_eq!(state.windows[&WindowId(1)].space, SPACE);
    }

    #[test]
    fn each_flag_is_independent_and_takes_effect_on_reload() {
        for focus_cross in [false, true] {
            for move_cross in [false, true] {
                let mut state = two_displays();
                side_window(&mut state, 2);
                placed(&mut state, 1, "1");
                let mut file = state.file.clone();
                file.navigation.focus_cross_display = focus_cross;
                file.navigation.move_cross_display = move_cross;
                state.handle(Event::LayoutFileChanged(file));
                let effects = state.handle(Event::Request(Request::Focus(Direction::Left)));
                assert_eq!(effects != [Effect::NothingToFocus], focus_cross);
                let effects = state.handle(Event::Request(Request::Move(Direction::Left)));
                assert_eq!(!effects.is_empty(), move_cross);
                assert_eq!(
                    state.windows[&WindowId(1)].space,
                    if move_cross { SIDE_SPACE } else { SPACE }
                );
            }
        }
    }

    #[test]
    fn local_targets_win_and_explicit_display_commands_ignore_the_flags() {
        let mut state = two_displays();
        side_window(&mut state, 2);
        placed(&mut state, 1, "1");
        placed(&mut state, 3, "2");
        assert_eq!(
            state.handle(Event::Request(Request::Focus(Direction::Left))),
            [Effect::Focus {
                window: WindowId(1)
            }]
        );
        let mut file = state.file.clone();
        file.navigation.focus_cross_display = false;
        file.navigation.move_cross_display = false;
        state.handle(Event::LayoutFileChanged(file));
        assert_eq!(
            state.handle(Event::Request(Request::FocusDisplay(Direction::Left))),
            [Effect::Focus {
                window: WindowId(2)
            }]
        );
        assert!(
            !state
                .handle(Event::Request(Request::MoveDisplay(Direction::Left)))
                .is_empty()
        );
    }

    #[test]
    fn empty_unmanaged_and_hidden_spaces_are_not_focus_destinations() {
        let mut state = two_displays();
        side_window(&mut state, 2);
        focus(&mut state, 2);
        placed(&mut state, 1, "1");
        state.handle(Event::SpaceShown {
            display: DisplayId(2),
            space: SpaceId(21),
        });
        assert_eq!(
            state.handle(Event::Request(Request::Focus(Direction::Left))),
            [Effect::NothingToFocus]
        );
        let mut state = beside_an_unmanaged_display();
        side_window(&mut state, 2);
        placed(&mut state, 1, "1");
        assert_eq!(
            state.handle(Event::Request(Request::Focus(Direction::Left))),
            [Effect::NothingToFocus]
        );
    }

    #[test]
    fn a_free_window_can_move_across_when_enabled() {
        let mut state = two_displays();
        let mut file = state.file.clone();
        file.navigation.move_cross_display = true;
        state.handle(Event::LayoutFileChanged(file));
        open(&mut state, 1);
        state.handle(Event::WindowFrameObserved {
            window: WindowId(1),
            frame: rect(100, 100, 200, 200),
        });
        assert!(
            !state
                .handle(Event::Request(Request::Move(Direction::Left)))
                .is_empty()
        );
        assert_eq!(state.windows[&WindowId(1)].space, SIDE_SPACE);
    }
}

mod window_swapping {
    use super::across_displays::{SIDE_SPACE, two_displays};
    use super::*;

    fn swap(state: &mut State, direction: &str) -> Vec<Effect> {
        state.handle(Event::Request(format!("swap {direction}").parse().unwrap()))
    }

    #[test]
    fn swaps_the_focused_window_with_the_front_window_of_the_neighboring_stack() {
        let mut state = state();
        placed(&mut state, 1, "1");
        placed(&mut state, 2, "2");
        placed(&mut state, 3, "2");
        focus(&mut state, 1);
        assert!(!swap(&mut state, "right").is_empty());
        assert_eq!(state.windows[&WindowId(1)].panel, Some(1));
        assert_eq!(state.windows[&WindowId(3)].panel, Some(0));
        assert_eq!(state.windows[&WindowId(2)].panel, Some(1));
        assert_eq!(state.focused, Some(WindowId(1)));
    }

    #[test]
    fn swaps_with_the_window_seen_in_that_direction_past_an_empty_panel() {
        let mut state = state();
        placed(&mut state, 1, "1");
        placed(&mut state, 2, "4");
        focus(&mut state, 1);
        swap(&mut state, "right");
        assert_eq!(state.windows[&WindowId(1)].panel, Some(3));
        assert_eq!(state.windows[&WindowId(2)].panel, Some(0));
    }

    fn swap_panel(state: &mut State, panel: &str) -> Vec<Effect> {
        state.handle(Event::Request(Request::SwapPanel(panel.to_owned())))
    }

    #[test]
    fn swaps_with_the_front_window_of_a_named_panel() {
        let mut state = state();
        placed(&mut state, 1, "1");
        placed(&mut state, 2, "4");
        focus(&mut state, 1);
        assert!(!swap_panel(&mut state, "4").is_empty());
        assert_eq!(state.windows[&WindowId(1)].panel, Some(3));
        assert_eq!(state.windows[&WindowId(2)].panel, Some(0));
        assert_eq!(state.focused, Some(WindowId(1)));
    }

    #[test]
    fn a_named_panel_is_found_by_its_alias_and_an_empty_one_is_a_move() {
        let mut state = state();
        placed(&mut state, 1, "2");
        swap_panel(&mut state, "left");
        assert_eq!(state.windows[&WindowId(1)].panel, Some(0));
    }

    #[test]
    fn swapping_with_its_own_or_an_unknown_panel_does_nothing() {
        let mut state = state();
        placed(&mut state, 1, "1");
        placed(&mut state, 2, "1");
        assert_eq!(swap_panel(&mut state, "1"), []);
        assert_eq!(swap_panel(&mut state, "9"), []);
        assert_eq!(state.windows[&WindowId(1)].panel, Some(0));
    }

    #[test]
    fn an_empty_target_is_a_move_and_the_edge_is_a_no_op_by_default() {
        let mut state = state();
        placed(&mut state, 1, "1");
        assert!(!swap(&mut state, "right").is_empty());
        assert_eq!(state.windows[&WindowId(1)].panel, Some(1));
        assert!(swap(&mut state, "right").is_empty());
    }

    #[test]
    fn free_source_and_target_windows_are_inferred_and_keep_their_restore_frames() {
        let mut state = state();
        for (id, frame) in [(1, rect(100, 100, 200, 200)), (2, rect(700, 100, 200, 200))] {
            open(&mut state, id);
            state.handle(Event::WindowFrameObserved {
                window: WindowId(id),
                frame,
            });
        }
        focus(&mut state, 1);
        swap(&mut state, "right");
        assert_eq!(state.windows[&WindowId(1)].panel, Some(1));
        assert_eq!(state.windows[&WindowId(2)].panel, Some(0));
        assert_eq!(
            state.handle(Event::Request(Request::TogglePlacement)),
            [set(1, rect(100, 100, 200, 200))]
        );
    }

    #[test]
    fn crossing_displays_uses_the_move_preference_and_swaps_both_spaces() {
        for allowed in [false, true] {
            let mut state = two_displays();
            state.handle(Event::WindowOpened {
                window: WindowId(2),
                space: SIDE_SPACE,
            });
            focus(&mut state, 2);
            place(&mut state, "2");
            placed(&mut state, 1, "1");
            let mut file = state.file.clone();
            file.navigation.move_cross_display = allowed;
            state.handle(Event::LayoutFileChanged(file));
            swap(&mut state, "left");
            assert_eq!(
                state.windows[&WindowId(1)].space,
                if allowed { SIDE_SPACE } else { SPACE }
            );
            assert_eq!(
                state.windows[&WindowId(2)].space,
                if allowed { SPACE } else { SIDE_SPACE }
            );
        }
    }
}

mod placement_indicators {
    use super::*;

    #[test]
    fn a_placement_outline_requires_the_observed_panel_position_and_size() {
        let mut state = state();
        placed(&mut state, 1, "2");
        let target = rect(600, 0, 600, 900);
        assert_eq!(state.placement_frame(WindowId(1), target), Some(target));
        for frame in [
            rect(601, 0, 600, 900),
            rect(600, 1, 600, 900),
            rect(600, 0, 599, 900),
            rect(600, 0, 600, 899),
        ] {
            assert_eq!(state.placement_frame(WindowId(1), frame), None);
        }
        assert_eq!(state.window_statuses()[0].panel, Some(2));
        assert_eq!(state.placement_frame(WindowId(1), target), Some(target));
        state.handle(Event::WindowFrameObserved {
            window: WindowId(1),
            frame: rect(100, 100, 300, 300),
        });
        assert_eq!(state.placement_frame(WindowId(1), target), Some(target));
    }

    #[test]
    fn placement_outlines_use_the_expanded_and_cascaded_layout_frames() {
        let mut state = state();
        placed(&mut state, 1, "2");
        open(&mut state, 2);
        let effects = place(&mut state, "2");
        let mut checked = 0;
        for effect in effects {
            if let Effect::SetFrame { window, frame } = effect {
                assert_eq!(state.placement_frame(window, frame), Some(frame));
                checked += 1;
            }
        }
        assert_eq!(checked, 2);
        assert_eq!(
            state.placement_frame(WindowId(1), rect(600, 0, 600, 450)),
            None
        );
    }

    #[test]
    fn free_dragged_paused_and_hidden_windows_have_no_placement_outline() {
        let mut state = state();
        let target = rect(600, 0, 600, 900);
        open(&mut state, 1);
        assert_eq!(state.placement_frame(WindowId(1), target), None);
        place(&mut state, "2");
        state.handle(Event::WindowDragStarted {
            window: WindowId(1),
        });
        assert_eq!(state.placement_frame(WindowId(1), target), None);
        state.handle(Event::WindowDragEnded {
            window: WindowId(1),
        });
        assert_eq!(state.placement_frame(WindowId(1), target), Some(target));
        state.pause();
        assert_eq!(state.placement_frame(WindowId(1), target), None);
        state.resume();
        state.handle(Event::SpaceShown {
            display: MAIN,
            space: SpaceId(11),
        });
        assert_eq!(state.placement_frame(WindowId(1), target), None);
        assert_eq!(state.placement_frame(WindowId(999), target), None);
    }

    #[test]
    fn distinguishes_assigned_and_free_windows_and_tracks_focus_without_using_their_frames() {
        let mut state = state();
        placed(&mut state, 1, "2");
        open(&mut state, 2);
        let status = state.window_statuses();
        assert_eq!(status[0].window, WindowId(1));
        assert_eq!(status[0].panel, Some(2));
        assert!(!status[0].focused);
        assert!(status[0].shown);
        assert_eq!(status[1].panel, None);
        assert!(status[1].focused);
        state.handle(Event::WindowMoved {
            window: WindowId(1),
            frame: SCREEN,
        });
        assert_eq!(state.window_statuses()[0].panel, None);
        state.handle(Event::WindowClosed {
            window: WindowId(1),
        });
        assert_eq!(state.window_statuses().len(), 1);
    }

    #[test]
    fn windows_on_hidden_spaces_or_unmanaged_displays_are_not_shown() {
        let mut state = state();
        placed(&mut state, 1, "1");
        state.handle(Event::SpaceShown {
            display: MAIN,
            space: SpaceId(11),
        });
        assert!(!state.window_statuses()[0].shown);
        connect(&mut state, vec![unmanaged(MAIN, SPACE)]);
        assert!(!state.window_statuses()[0].shown);
    }
}

#[test]
fn an_unapplied_frame_is_not_cached_as_a_successful_placement() {
    let mut state = state();
    placed(&mut state, 1, "2");
    state.handle(Event::WindowFrameObserved {
        window: WindowId(1),
        frame: rect(100, 100, 600, 900),
    });
    assert_eq!(place(&mut state, "2"), [set(1, rect(600, 0, 600, 900))]);
}

mod recovery {
    use super::*;
    use crate::{RulesFile, Snapshot, WindowIdentity};

    fn identities() -> Vec<(WindowId, WindowIdentity)> {
        (1..=3)
            .map(|id| {
                (
                    WindowId(id),
                    WindowIdentity {
                        app: "Editor".into(),
                        bundle_id: None,
                        pid: 1,
                        number: Some(id as u32),
                        title: format!("document {id}"),
                    },
                )
            })
            .collect()
    }

    #[test]
    fn a_restart_restores_layout_all_stacks_and_original_free_frames() {
        let mut original = state();
        for id in 1..=2 {
            open(&mut original, id);
            original.handle(Event::WindowFrameObserved {
                window: WindowId(id),
                frame: rect(20, 30, 400, 300),
            });
            place(&mut original, "1");
        }
        original.handle(Event::Request(Request::LayoutUse("one".into())));
        let snapshot = original.snapshot(&identities());
        let roundtrip: Snapshot = snapshot.to_json().unwrap().parse().unwrap();
        assert_eq!(snapshot, roundtrip);
        let mut restarted = state();
        open(&mut restarted, 1);
        open(&mut restarted, 2);
        let outcome = restarted.restore_snapshot(&roundtrip, &identities());
        assert_eq!(outcome.applied, 2);
        assert_eq!(restarted.screens[&MAIN].layout.as_deref(), Some("one"));
        assert_eq!(
            restarted
                .window_statuses()
                .iter()
                .filter(|w| w.panel == Some(1))
                .count(),
            2
        );
        assert!(
            !outcome
                .effects
                .iter()
                .any(|effect| matches!(effect, Effect::Focus { .. }))
        );
        focus(&mut restarted, 1);
        assert!(
            restarted
                .handle(Event::Request(Request::TogglePlacement))
                .contains(&set(1, rect(20, 30, 400, 300)))
        );
    }

    #[test]
    fn missing_windows_and_removed_layouts_do_not_guess_destinations() {
        let mut original = state();
        placed(&mut original, 1, "1");
        let mut snapshot = original.snapshot(&identities());
        snapshot.displays[0].layout = "removed".into();
        let mut restarted = state();
        open(&mut restarted, 1);
        let outcome = restarted.restore_snapshot(&snapshot, &identities());
        assert_eq!(outcome.applied, 0);
        assert_eq!(restarted.windows[&WindowId(1)].panel, None);
    }

    #[test]
    fn rules_arrange_all_matching_existing_windows_without_changing_focus() {
        let mut state = state();
        open(&mut state, 1);
        open(&mut state, 2);
        let rules: RulesFile = "[[rules]]\napp='Editor'\ndisplay='Main'\npanel=2"
            .parse()
            .unwrap();
        let outcome = state.apply_rules(&rules, &identities());
        assert_eq!(outcome.applied, 2);
        assert_eq!(state.focused, Some(WindowId(2)));
        assert_eq!(state.windows[&WindowId(1)].panel, Some(1));
        assert_eq!(state.windows[&WindowId(2)].panel, Some(1));
        assert_eq!(outcome.effects.len(), 2);
    }
}

mod recovery_replacement {
    use super::*;
    use crate::WindowIdentity;

    #[test]
    fn applying_captured_rules_keeps_unmatched_assignments() {
        let mut state = state();
        let identities = vec![(
            WindowId(1),
            WindowIdentity {
                app: "Editor".into(),
                bundle_id: None,
                pid: 1,
                number: Some(1),
                title: "document".into(),
            },
        )];
        placed(&mut state, 1, "1");
        let snapshot = state.snapshot(&identities);
        placed(&mut state, 2, "4");
        state.restore_snapshot(&snapshot, &identities);
        assert_eq!(state.windows[&WindowId(2)].panel, Some(3));
        assert_eq!(state.windows[&WindowId(1)].panel, Some(0));
    }

    #[test]
    fn restoring_layouts_does_not_depend_on_the_focused_display() {
        let rules = format!(
            "{RULES}\n[[display_rules]]\nname = \"other\"\nmatch = [{{ field = \"name\", equals = \"Other\" }}]\nlayouts = [\"two\", \"one\"]\n"
        );
        let two_displays = || {
            let mut state = state();
            state.handle(Event::DisplaysChanged(vec![
                display(MAIN, "Main", SPACE),
                display(DisplayId(2), "Other", SpaceId(20)),
            ]));
            follow_rules(&mut state, &rules);
            state
        };
        let mut original = two_displays();
        original.screens.get_mut(&MAIN).unwrap().layout = Some("one".into());
        let snapshot = original.snapshot(&[]);
        let mut restarted = two_displays();
        restarted.restore_snapshot(&snapshot, &[]);
        assert_eq!(restarted.screens[&MAIN].layout.as_deref(), Some("one"));
        assert_eq!(
            restarted.screens[&DisplayId(2)].layout.as_deref(),
            Some("two")
        );
    }
}

#[test]
fn recovery_adapts_original_frame_space_to_a_new_login() {
    let mut original = state();
    open(&mut original, 1);
    original.handle(Event::WindowFrameObserved {
        window: WindowId(1),
        frame: rect(20, 30, 400, 300),
    });
    place(&mut original, "1");
    let identity = crate::WindowIdentity {
        app: "Editor".into(),
        bundle_id: None,
        pid: 1,
        number: Some(1),
        title: "doc".into(),
    };
    let identities = vec![(WindowId(1), identity)];
    let snapshot = original.snapshot(&identities);
    let mut restarted = State::new(CONFIG.parse().unwrap());
    let new_space = SpaceId(999);
    connect(&mut restarted, vec![display(MAIN, "Main", new_space)]);
    restarted.handle(Event::WindowOpened {
        window: WindowId(1),
        space: new_space,
    });
    focus(&mut restarted, 1);
    restarted.restore_snapshot(&snapshot, &identities);
    restarted.handle(Event::Request(Request::TogglePlacement));
    assert_eq!(restarted.windows[&WindowId(1)].space, new_space);
}

#[test]
fn captured_snapshots_apply_as_ordinary_rule_sets() {
    let mut original = state();
    placed(&mut original, 1, "2");
    let identity = crate::WindowIdentity {
        app: "Editor".into(),
        bundle_id: None,
        pid: 1,
        number: Some(1),
        title: "doc".into(),
    };
    let identities = vec![(WindowId(1), identity)];
    let captured = original.snapshot(&identities);
    let rules = captured.to_rules();
    let mut a = state();
    let mut b = state();
    open(&mut a, 1);
    open(&mut b, 1);
    let applied = a.apply_rules(&rules, &identities);
    let restored = b.restore_snapshot(&captured, &identities);
    assert_eq!(applied.applied, 1);
    assert_eq!(applied.effects, restored.effects);
    assert_eq!(a.snapshot(&identities), b.snapshot(&identities));
}

mod attribute_rules {
    use super::*;
    use crate::{AttributeValue, RulesFile};
    fn rules(panel: usize, layout: Option<&str>) -> RulesFile {
        let layout = layout.map_or(String::new(), |name| format!("layout='{name}'\n"));
        format!("version=1\n[[display_rules]]\nname='wide'\nmatch=[{{field='orientation',equals='landscape'}}]\n{layout}[[window_rules]]\nmatch=[{{field='application.name',equals='Editor'}}]\ndisplay='wide'\npanel={panel}").parse().unwrap()
    }
    fn identities() -> Vec<(WindowId, crate::WindowIdentity)> {
        vec![(
            WindowId(1),
            crate::WindowIdentity {
                app: "Editor".into(),
                bundle_id: None,
                pid: 1,
                number: Some(1),
                title: "doc".into(),
            },
        )]
    }
    #[test]
    fn invalid_first_destination_does_not_fall_through_or_change_placement() {
        let mut state = state();
        open(&mut state, 1);
        let mut rules = rules(99, None);
        let mut second = rules.window_rules[0].clone();
        second.panel = 1;
        rules.window_rules.push(second);
        let outcome = state.apply_rules(&rules, &identities());
        assert_eq!(outcome.applied, 0);
        assert!(outcome.effects.is_empty());
        assert_eq!(state.windows[&WindowId(1)].panel, None);
        assert!(
            outcome
                .diagnostics
                .iter()
                .any(|d| d.reason.contains("unavailable"))
        );
    }
    #[test]
    fn frozen_geometry_is_used_before_remapping_and_effects_are_batched() {
        let mut state = state();
        placed(&mut state, 1, "1");
        placed(&mut state, 2, "4");
        let mut observed = state.rule_observations(&identities());
        observed.windows[0]
            .attributes
            .insert("size.width".into(), AttributeValue::Number(400.5));
        let mut rules = rules(1, Some("one"));
        rules.window_rules[0]
            .selector
            .conditions
            .push(crate::Condition::equals(
                "size.width",
                AttributeValue::Number(400.5),
            ));
        let outcome = state.apply_rules_observed(&rules, &observed);
        assert_eq!(outcome.applied, 1);
        assert_eq!(outcome.layouts_applied, 1);
        assert_eq!(state.windows[&WindowId(2)].panel, Some(0));
        let frames: Vec<_> = outcome
            .effects
            .iter()
            .filter_map(|effect| {
                if let Effect::SetFrame { window, .. } = effect {
                    Some(window)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(frames.len(), 2);
        assert_ne!(frames[0], frames[1]);
    }
    #[test]
    fn unavailable_layout_blocks_dependent_placement() {
        let mut state = state();
        open(&mut state, 1);
        let outcome = state.apply_rules(&rules(1, Some("missing")), &identities());
        assert_eq!(outcome.applied, 0);
        assert!(outcome.effects.is_empty());
        assert_eq!(state.screens[&MAIN].layout.as_deref(), Some("two"));
    }
}

#[test]
fn restoring_a_snapshot_does_not_reassign_a_window_to_another_space() {
    let mut state = state();
    placed(&mut state, 1, "1");
    let identities = vec![(
        WindowId(1),
        crate::WindowIdentity {
            app: "Editor".into(),
            bundle_id: None,
            pid: 1,
            number: Some(1),
            title: "doc".into(),
        },
    )];
    let snapshot = state.snapshot(&identities);
    state.handle(Event::SpaceShown {
        display: MAIN,
        space: SpaceId(99),
    });
    state.handle(Event::WindowSpaceChanged {
        window: WindowId(1),
        space: SpaceId(99),
    });
    let outcome = state.restore_snapshot(&snapshot, &identities);
    assert_eq!(outcome.applied, 0);
    assert_eq!(state.windows[&WindowId(1)].space, SpaceId(99));
    assert!(outcome.effects.is_empty());
}

#[test]
fn toggling_placement_keeps_the_current_space_after_a_display_move() {
    let mut state = state();
    connect(
        &mut state,
        vec![
            display(MAIN, "Main", SPACE),
            DisplayInfo {
                frame: rect(1200, 0, 1200, 900),
                ..display(DisplayId(2), "Main", SpaceId(20))
            },
        ],
    );
    open(&mut state, 1);
    state.handle(Event::WindowFrameObserved {
        window: WindowId(1),
        frame: rect(20, 30, 400, 300),
    });
    place(&mut state, "1");
    state.handle(Event::Request(Request::MoveDisplay(Direction::Right)));
    let current_space = state.windows[&WindowId(1)].space;
    state.handle(Event::Request(Request::TogglePlacement));
    assert_eq!(state.windows[&WindowId(1)].space, current_space);
    assert_eq!(state.windows[&WindowId(1)].panel, None);
}

#[test]
fn a_late_discovery_recovers_the_saved_panel_and_free_frame_without_focus_effects() {
    let mut original = state();
    open(&mut original, 1);
    original.handle(Event::WindowFrameObserved {
        window: WindowId(1),
        frame: rect(20, 30, 400, 300),
    });
    place(&mut original, "2");
    let identities = vec![(
        WindowId(1),
        crate::WindowIdentity {
            app: "Editor".into(),
            bundle_id: None,
            pid: 1,
            number: Some(1),
            title: "doc".into(),
        },
    )];
    let saved = original.snapshot(&identities);
    let mut restarted = state();
    let pending = saved.unobserved(&restarted.rule_observations(&[]));
    let mut autosaved = restarted.snapshot(&[]);
    pending.merge_into(&mut autosaved);
    assert_eq!(autosaved.windows, saved.windows);
    open(&mut restarted, 1);
    let mut rules = autosaved.to_rules();
    for display in &mut rules.display_rules {
        display.layout = None;
    }
    let outcome = restarted.apply_rules(&rules, &identities);
    assert_eq!(outcome.applied, 1);
    assert!(
        !outcome
            .effects
            .iter()
            .any(|effect| matches!(effect, Effect::Focus { .. }))
    );
    assert_eq!(restarted.windows[&WindowId(1)].panel, Some(1));
    assert!(
        restarted
            .handle(Event::Request(Request::TogglePlacement))
            .contains(&set(1, rect(20, 30, 400, 300)))
    );
}

#[test]
fn restoring_a_discovered_hidden_space_keeps_membership_and_the_shown_space() {
    let mut original = state();
    placed(&mut original, 1, "1");
    let identities = vec![(
        WindowId(1),
        crate::WindowIdentity {
            app: "Editor".into(),
            bundle_id: None,
            pid: 1,
            number: Some(1),
            title: "doc".into(),
        },
    )];
    let saved = original.snapshot(&identities);
    let mut restarted = State::new(CONFIG.parse().unwrap());
    connect(&mut restarted, vec![display(MAIN, "Main", SpaceId(99))]);
    restarted.handle(Event::SpaceDiscovered {
        display: MAIN,
        space: SPACE,
    });
    restarted.handle(Event::WindowOpened {
        window: WindowId(1),
        space: SPACE,
    });
    let outcome = restarted.restore_snapshot(&saved, &identities);
    assert_eq!(outcome.applied, 1);
    assert_eq!(restarted.window_space(WindowId(1)), Some(SPACE));
    assert_eq!(restarted.screens[&MAIN].space, SpaceId(99));
    assert!(!restarted.window_statuses()[0].shown);
    assert_eq!(restarted.snapshot(&identities).windows.len(), 1);
}

mod display_hints {
    use super::*;

    const LEFT: DisplayId = DisplayId(2);
    const BELOW: DisplayId = DisplayId(3);

    /// The main display, one to its left, and one below it.
    fn three_displays() -> State {
        let mut state = state();
        let at = |id, space, frame| DisplayInfo {
            frame,
            bounds: frame,
            ..display(id, "Main", space)
        };
        connect(
            &mut state,
            vec![
                display(MAIN, "Main", SPACE),
                at(LEFT, SpaceId(20), rect(-1200, 0, 1200, 900)),
                at(BELOW, SpaceId(30), rect(0, 900, 1200, 900)),
            ],
        );
        state.handle(Event::HotkeyFileChanged(
            r#"
            [bindings]
            alt-left = "focus display left"
            ctrl-alt-left = "move display left"
            alt-down = "focus display down"
            "#
            .parse()
            .unwrap(),
        ));
        open(&mut state, 1);
        state
    }

    fn hotkeys(texts: &[&str]) -> Vec<Hotkey> {
        texts.iter().map(|text| text.parse().unwrap()).collect()
    }

    #[test]
    fn every_other_display_is_hinted_with_its_direction_and_shortcuts() {
        let state = three_displays();
        assert_eq!(
            state.display_hints(),
            [
                DisplayHint {
                    display: LEFT,
                    frame: rect(-1200, 0, 1200, 900),
                    direction: Direction::Left,
                    focus: hotkeys(&["alt-left"]),
                    moves: hotkeys(&["ctrl-alt-left"]),
                },
                DisplayHint {
                    display: BELOW,
                    frame: rect(0, 900, 1200, 900),
                    direction: Direction::Down,
                    focus: hotkeys(&["alt-down"]),
                    moves: Vec::new(),
                },
            ]
        );
    }

    #[test]
    fn the_hints_go_where_the_display_commands_go_from_the_focused_window() {
        let mut state = three_displays();
        state.handle(Event::WindowOpened {
            window: WindowId(2),
            space: SpaceId(20),
        });
        focus(&mut state, 2);
        let hinted: Vec<_> = state
            .display_hints()
            .into_iter()
            .map(|hint| (hint.display, hint.direction))
            .collect();
        assert_eq!(hinted, [(MAIN, Direction::Right), (BELOW, Direction::Down)]);
    }

    #[test]
    fn without_a_focused_window_no_display_is_hinted() {
        let mut state = three_displays();
        state.handle(Event::UnmanagedFocused);
        assert_eq!(state.display_hints(), []);
    }
}

mod panel_hints {
    use super::*;

    fn hotkeys(texts: &[&str]) -> Vec<Hotkey> {
        texts.iter().map(|text| text.parse().unwrap()).collect()
    }

    fn hinted() -> State {
        let mut state = state();
        state.handle(Event::HotkeyFileChanged(
            r#"
            [bindings]
            alt-1 = "focus panel 1"
            ctrl-alt-1 = "place 1"
            ctrl-alt-a = "place left"
            alt-l = "focus right"
            ctrl-alt-l = "move right"
            alt-shift-l = "swap right"
            alt-shift-3 = "swap panel 3"
            alt-h = "focus left"
            "#
            .parse()
            .unwrap(),
        ));
        placed(&mut state, 1, "2");
        placed(&mut state, 2, "1");
        state
    }

    #[test]
    fn each_panel_lists_the_shortcuts_that_focus_move_and_swap_into_it() {
        let hints = hinted().panel_hints(Point { x: 100, y: 100 });
        let shortcuts: Vec<_> = hints
            .iter()
            .map(|hint| (hint.area.number, &hint.focus, &hint.moves, &hint.swaps))
            .collect();
        assert_eq!(
            shortcuts,
            [
                (
                    1,
                    &hotkeys(&["alt-1"]),
                    &hotkeys(&["ctrl-alt-1", "ctrl-alt-a"]),
                    &hotkeys(&[]),
                ),
                (
                    2,
                    &hotkeys(&["alt-l"]),
                    &hotkeys(&["ctrl-alt-l"]),
                    &hotkeys(&["alt-shift-l"]),
                ),
                (3, &hotkeys(&[]), &hotkeys(&[]), &hotkeys(&["alt-shift-3"])),
                (4, &hotkeys(&[]), &hotkeys(&[]), &hotkeys(&[])),
            ]
        );
    }

    #[test]
    fn the_panel_of_the_focused_window_is_marked() {
        let mut state = hinted();
        focus(&mut state, 1);
        let hints = state.panel_hints(Point { x: 100, y: 100 });
        let focused: Vec<_> = hints.iter().map(|hint| hint.focused).collect();
        assert_eq!(focused, [false, true, false, false]);
        state.handle(Event::UnmanagedFocused);
        let hints = state.panel_hints(Point { x: 100, y: 100 });
        assert!(hints.iter().all(|hint| !hint.focused));
    }

    #[test]
    fn a_panel_on_a_display_without_the_focused_window_lists_no_shortcuts() {
        let mut state = hinted();
        state.handle(Event::UnmanagedFocused);
        let hints = state.panel_hints(Point { x: 100, y: 100 });
        assert!(
            hints.iter().all(|hint| hint.focus.is_empty()
                && hint.moves.is_empty()
                && hint.swaps.is_empty())
        );
    }

    #[test]
    fn directional_shortcuts_follow_the_focused_window() {
        let mut state = hinted();
        focus(&mut state, 1);
        let hints = state.panel_hints(Point { x: 100, y: 100 });
        assert_eq!(hints[0].focus, hotkeys(&["alt-1", "alt-h"]));
        assert_eq!(hints[1].focus, hotkeys(&[]));
    }
}

mod paused {
    use super::*;

    #[test]
    fn rules_applied_while_paused_move_windows_only_on_resume() {
        let mut state = state();
        open(&mut state, 1);
        let rules: crate::RulesFile = "[[rules]]\napp='Editor'\ndisplay='Main'\npanel=2"
            .parse()
            .unwrap();
        let identities = [(
            WindowId(1),
            crate::WindowIdentity {
                app: "Editor".into(),
                bundle_id: None,
                pid: 1,
                number: Some(1),
                title: "document 1".into(),
            },
        )];
        state.pause();
        let outcome = state.apply_rules(&rules, &identities);
        assert_eq!(outcome.applied, 1);
        assert!(
            !outcome
                .effects
                .iter()
                .any(|effect| matches!(effect, Effect::SetFrame { .. }))
        );
        assert_eq!(state.resume(), [set(1, rect(600, 0, 600, 900))]);
    }

    #[test]
    fn hotkeys_change_nothing_while_paused() {
        let mut state = state();
        placed(&mut state, 1, "1");
        state.handle(Event::HotkeyFileChanged(
            "[bindings]\n\"cmd-alt-2\" = \"place 2\"".parse().unwrap(),
        ));
        state.pause();
        assert_eq!(
            state.handle(Event::HotkeyPressed("cmd-alt-2".parse().unwrap())),
            []
        );
        assert_eq!(state.windows[&WindowId(1)].panel, Some(0));
    }

    #[test]
    fn requests_change_nothing_while_paused() {
        let mut state = state();
        placed(&mut state, 1, "1");
        state.pause();
        assert_eq!(place(&mut state, "2"), []);
        assert_eq!(state.windows[&WindowId(1)].panel, Some(0));
    }

    #[test]
    fn events_move_no_window_while_paused() {
        let mut state = state();
        placed(&mut state, 1, "2");
        placed(&mut state, 2, "4");
        state.pause();
        assert_eq!(
            state.handle(Event::WindowClosed {
                window: WindowId(2)
            }),
            []
        );
    }

    #[test]
    fn a_window_moved_while_paused_keeps_its_panel() {
        let mut state = state();
        placed(&mut state, 1, "1");
        state.pause();
        state.handle(Event::WindowMoved {
            window: WindowId(1),
            frame: rect(100, 100, 500, 400),
        });
        assert_eq!(state.resume(), [set(1, rect(0, 0, 600, 900))]);
    }

    #[test]
    fn resuming_lays_out_every_placed_window_again() {
        let mut state = state();
        placed(&mut state, 1, "2");
        placed(&mut state, 2, "4");
        state.pause();
        state.handle(Event::WindowClosed {
            window: WindowId(2),
        });
        assert_eq!(state.resume(), [set(1, rect(600, 0, 600, 900))]);
    }

    #[test]
    fn resuming_when_not_paused_does_nothing() {
        let mut state = state();
        placed(&mut state, 1, "1");
        assert_eq!(state.resume(), []);
    }
}
