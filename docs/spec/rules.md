# Placement rules

A rule selects displays or existing windows by their attributes and describes
an action for them. Display rules assign available layout families and can select their active
member; window rules select display and panel destinations. Handwritten rules and snapshots become the same
internal rule representation and use the same evaluator and placement executor.
Their files and user-facing operations remain separate; see
[placement recovery](recovery.md).

## Attributes and conditions

A condition consists of an attribute path and a comparison. Conditions within
one selector are combined with AND. Condition order does not affect matching.
The initial format has no OR or NOT operators.

Attributes are scalar strings, finite numbers, or booleans. A missing value,
including a value unavailable on the current OS, never matches a condition.
An empty string is a present value and can be matched explicitly. Strings are
compared as reported, without implicit case folding or Unicode normalization.

### Display attributes

| Path                                            | Type   | Meaning                                             |
| ----------------------------------------------- | ------ | --------------------------------------------------- |
| `identifier`                                    | string | The platform's display identifier                   |
| `name`                                          | string | The system-reported display name                    |
| `aspect_ratio`                                  | number | Full logical width divided by height after rotation |
| `orientation`                                   | string | `landscape`, `portrait`, or `square` after rotation |
| `position.x`, `position.y`                      | number | Top-left position of the full display bounds        |
| `size.width`, `size.height`                     | number | Full display size after rotation                    |
| `work_area.position.x`, `work_area.position.y`  | number | Top-left position of the usable work area           |
| `work_area.size.width`, `work_area.size.height` | number | Usable size excluding system-reserved areas         |
| `metadata.<os>.<key>`                           | scalar | Additional platform-reported metadata               |

Orientation is derived from the full logical display bounds after rotation:
`landscape` when width exceeds height, `portrait` when height exceeds width,
and `square` when they are equal. It does not depend on the work area or the
panel layout. An upside-down display keeps the same orientation classification.
`aspect_ratio` uses these same bounds and is unavailable unless both dimensions
are finite and positive. Neither value depends on the current work area.

An identifier's lifetime follows the platform's guarantees. The rule system
does not assume that every identifier survives reconnecting a display or
restarting the OS. Adapters document identifier representation and lifetime.
Names need not be unique.

### Window attributes

| Path                        | Type   | Meaning                                                           |
| --------------------------- | ------ | ----------------------------------------------------------------- |
| `application.identifier`    | string | The platform's application identifier, such as `com.apple.Safari` |
| `application.name`          | string | The system-reported application name                              |
| `application.process_id`    | number | The owning process's current identifier                           |
| `identifier`                | string | The platform's native window identifier                           |
| `title`                     | string | The current window title                                          |
| `position.x`, `position.y`  | number | Top-left position of the outer window frame                       |
| `size.width`, `size.height` | number | Outer window size                                                 |
| `metadata.<os>.<key>`       | scalar | Additional platform-reported metadata                             |

Window geometry includes decorations belonging to the frame and excludes
shadows. Process and window identifiers can be temporary; they are not document
identifiers and do not imply that an application should be launched.

### Coordinates and platform metadata

Display and window geometry uses the same global logical coordinate space.
The primary display's top-left corner is `(0, 0)`; x increases rightward and y
downward. Displays to the left or above it can have negative coordinates.
Dimensions and tolerances use logical display units, not physical pixels.
Matching uses reported values without rounding them first.

Display bounds and work areas are distinct attributes. Moving a menu bar or
Dock can change a work area without changing the full display bounds.

Platform extensions live under `metadata.<os>.<key>`, for example
`metadata.macos.subrole`. Each adapter documents the names, scalar types,
meaning, and availability of its exposed metadata; see
[macOS metadata](rule-metadata-macos.md). Metadata from another OS,
or a key the adapter does not expose, is unavailable and therefore does not
match. Collections and objects are not directly comparable scalar values.

## Comparisons

A condition uses exactly one comparison from the following table.

| Form                              | Accepted values                | Meaning                                                 |
| --------------------------------- | ------------------------------ | ------------------------------------------------------- |
| `equals = VALUE`                  | string, finite number, boolean | Exact typed equality                                    |
| `regex = PATTERN`                 | string                         | A regular expression matches some part of the attribute |
| `at_least = MIN`                  | finite number                  | Numeric value greater than or equal to MIN              |
| `range = [MIN, MAX]`              | two finite numbers             | Inclusive numeric range                                 |
| `near = VALUE, tolerance = DELTA` | finite numbers                 | Inclusive range from `VALUE - DELTA` to `VALUE + DELTA` |

Numeric comparisons do not convert strings to numbers. Boolean equality does
not equate `true` with `1`. Integer and fractional spellings denote the same
numeric value when their values are equal.

Ranges require `MIN <= MAX`. Tolerances must be nonnegative. A tolerance is an
absolute distance, not a percentage. Matching a position or size means testing
its components, such as x and y, with separate conditions.

Regular expressions are Unicode-aware and case-sensitive by default. They
support literals, character classes, grouping, alternation, repetition, anchors,
and inline case-insensitive flags such as `(?i)`. Backreferences and lookaround
are not supported. Patterns match substrings; `^` and `$` anchor a pattern when
whole-string matching is required. A pattern is validated when the file loads.

## Selection and precedence

A selector must contain at least one condition. Every condition must match the
same target. A rule's optional `selection` controls candidate cardinality:

- `all` selects every matching target and is the default.
- `unique` selects a target only when exactly one matches. Zero or several
  matches select nothing.

Cardinality is evaluated against the complete set of eligible targets, before
rule precedence removes any target. A previous rule cannot make an ambiguous
selector unique by claiming one of its candidates.

Display rules can assign a family with `layouts` and request a selection with
`layout`. For each display, the first selecting personal rule with `layouts`
supplies the complete family. Built-in fallback rules are considered afterward.
Independently, the first selecting rule with `layout` supplies the explicit
selection action when the rule set is applied. A selector with neither action
can still name a window destination. These responsibilities are not merged with
layout definitions. See [display policies](display-policies.md).

For each window, the first selecting window rule supplies its complete placement
action. Actions from later rules are not merged into it. If that action cannot
be carried out, it is skipped rather than replaced by a later rule's action.
A new application of a different rule set can subsequently change the placement.

## Application

One application evaluates current metadata once, before any requested layout or
placement changes. All conditions and candidate counts use that same observation.
Changing a frame during application does not trigger another evaluation pass.
Rules apply to currently existing, eligible managed windows; they do not launch
applications, change keyboard focus, or switch Spaces.

Personal display-family policies are active automatically, including when window
rules are not enabled at startup. Policy reevaluation preserves a permitted
selection. Explicitly applying a rule set additionally carries out its `layout`
selection actions and window actions. The policy is resolved before selection
and panel destinations, using the same frozen observation. Layout definitions remain in the layout configuration; rules refer
to their names. A layout change remaps existing panel assignments using the same
behaviour as an interactive layout change. Window destinations are then applied
as a batch, so downward expansion and stacking account for the complete result.

A window destination refers to a named display rule in the same rule set. That
selector must select exactly one connected, managed display. If it selects none
or several, the window action is skipped. Destination selectors do not silently
fall back to a different display. Each binding uses the display rule's selected
candidates independently of which rule supplied that display's layout action.

A missing layout, a layout not allowed for its display, an unavailable
destination, or a panel absent from the resulting layout makes the dependent
action unavailable. Unrelated valid actions can still
be applied. When a display's winning explicit layout-selection action fails,
window destinations on that display are unavailable for that application; a
panel number is not reinterpreted in the old active layout. Losing selection
actions are ignored and cannot invalidate a destination. Without an explicit
selection action, destinations use the currently active layout. Snapshot window
actions additionally depend on their captured layout as described in
[recovery](recovery.md).

Applying a window rule does not require the window to have focus or
to already belong to a panel.

Windows not selected by a window rule keep their assignments. Their geometry
can still change when a display layout action remaps their panels, or when a
changed panel's occupancy affects gravity or stacking. A rule does not release
an unmatched window merely because its source is a snapshot.

## Handwritten file format

The handwritten file uses TOML. Its schema version is independent of the
machine-managed snapshot format. Version 1 has these top-level fields:

| Field           | Type            | Meaning                                                                      |
| --------------- | --------------- | ---------------------------------------------------------------------------- |
| `version`       | integer         | Required; `1` for this format                                                |
| `display_rules` | array of tables | Display selectors, family policies, and selection actions; defaults to empty |
| `window_rules`  | array of tables | Window selectors and placement actions; defaults to empty                    |

Display rule fields:

| Field       | Type                                    | Meaning                                                 |
| ----------- | --------------------------------------- | ------------------------------------------------------- |
| `name`      | nonempty string                         | Unique name for this display selector within the file   |
| `match`     | nonempty array of conditions            | Conditions on display attributes                        |
| `selection` | string                                  | `all` or `unique`; defaults to `all`                    |
| `layouts`   | nonempty array of distinct layout names | Optional available family; its first member is initial  |
| `layout`    | nonempty string                         | Optional explicit selection when applying this rule set |

Window rule fields:

| Field       | Type                         | Meaning                                                   |
| ----------- | ---------------------------- | --------------------------------------------------------- |
| `name`      | nonempty string              | Optional diagnostic name, unique among named window rules |
| `match`     | nonempty array of conditions | Conditions on window attributes                           |
| `selection` | string                       | `all` or `unique`; defaults to `all`                      |
| `display`   | nonempty string              | Name of a display rule in this file                       |
| `panel`     | positive integer             | One-based panel number in the destination layout          |

Every condition has a `field` string and one comparison as described above.
The `tolerance` member is required with `near` and is invalid without it. Arrays
in `range` contain exactly two numbers. `equals` does not accept null, arrays,
or objects. OS metadata paths must contain an OS namespace and a nonempty key.

For example:

```toml
version = 1

[[display_rules]]
name = "wide"
selection = "unique"
match = [
  { field = "name", equals = "DELL U4025QW" },
  { field = "orientation", equals = "landscape" },
  { field = "position.x", near = 0, tolerance = 32 },
  { field = "aspect_ratio", at_least = 2 },
]
layouts = ["wide", "wide-center"]
layout = "wide"

[[display_rules]]
name = "portrait"
selection = "unique"
match = [
  { field = "name", regex = '^DELL S2725' },
  { field = "orientation", equals = "portrait" },
  { field = "position.x", range = [-2000, -1700] },
]
layouts = ["portrait"]

[[window_rules]]
name = "safari-documents"
match = [
  { field = "application.identifier", equals = "com.apple.Safari" },
  { field = "title", regex = 'Documentation|Reference' },
  { field = "size.width", range = [600, 2000] },
]
display = "wide"
panel = 2

[[window_rules]]
name = "slack"
match = [
  { field = "application.name", equals = "Slack" },
]
display = "portrait"
panel = 2
```

## Validation and reporting

Invalid syntax, unknown schema versions, unknown structural keys, duplicate
names, missing references to display rules, empty selectors, unknown common
attribute paths, invalid comparison operands, and invalid regular expressions
reject the whole file before any action is applied. Family names must resolve
in the layout catalog. A `layout` supplied together with `layouts` must belong
to that family. A selection-only action is checked against the target's resolved
family at application time. Operator types must agree
with known attribute types.

An OS metadata key can be structurally valid but unavailable. If its type is
known, incompatible operators reject the file. If the type is unknown, a value
of an incompatible type does not match at evaluation. Unavailable metadata and
runtime destination failures do not turn a condition into a wildcard.

Applying rules reports which actions were applied or skipped and the reasons
for skipped actions. Diagnostics identify the source and rule name or position.
A failed load or reload leaves the current layouts and placements intact.
Rule files are watched for display-policy changes; this never automatically
reapplies their window or explicit layout-selection actions. `rules apply` and
the startup `apply_rules` option request those actions.

## Snapshots

Capturing a snapshot records the current selected layouts, window destinations,
stack order, and the original free frames needed for placement release. Its
codec converts those records into this same rule and action model when applied.
A snapshot is not a different kind of placement operation.

Observed metadata and selector conditions are separate. Recording a title,
position, or size does not automatically require it to match during recovery.
Capture chooses which attributes identify a target; identity selectors normally
use `unique` selection to avoid assigning an ambiguous window or display.

The executor does not weaken captured conditions or introduce implicit matching
fallbacks. The choice of identity and fallback policy when an application has
restarted belongs to snapshot capture/recovery policy, outside this rule format.
Additional captured actions preserve stack order and the original free frame;
they are optional in the common internal model and use ordinary placement
behaviour when omitted.

An empty handwritten file is a valid empty rule set; built-in display policies
remain available. Machine snapshots carry selection-only display actions, not
family definitions, so recovery cannot broaden the available layouts.
