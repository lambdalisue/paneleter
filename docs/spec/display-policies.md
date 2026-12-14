# Display policies and standard layouts

Every display has an ordered family of available layouts and one active member.
[Display rules](rules.md) assign the family. Layout definitions contain no
display matching. A family is a nonempty list of distinct catalog names; its
first member is the initial selection.

## Standard catalog

Shape descriptions always state columns and rows explicitly. Horizontal ratios
are listed left to right; vertical ratios are listed top to bottom.

| Name             | Columns | Panels per column | Column weights | Vertical weights in each column |
| ---------------- | ------- | ----------------- | -------------- | ------------------------------- |
| `wide`           | 3       | 2                 | `1:1:1`        | `1:1`                           |
| `wide-center`    | 3       | 2                 | `1:2:1`        | `1:1`                           |
| `standard`       | 2       | 2                 | `1:1`          | `1:1`                           |
| `standard-left`  | 2       | 2                 | `2:1`          | `1:1`                           |
| `standard-right` | 2       | 2                 | `1:2`          | `1:1`                           |
| `portrait`       | 1       | 3                 | `1`            | `1:1:1`                         |

Panels of the two-row layouts are named after the six keys above the arrow keys,
by position: `insert`, `home`, `pageup` across the top row and `delete`, `end`,
`pagedown` across the bottom. A two-column layout drops the middle column's
names, keeping its corners at `insert`, `pageup`, `delete` and `pagedown`.
`portrait` panels have no aliases.

## Automatic family selection

Built-in display rules are fallback policies, considered after personal policies.
They use the full logical display bounds after rotation, not the work area,
physical diagonal, or pixel resolution. `aspect_ratio` is width divided by
height. Both dimensions must be finite and positive; unavailable geometry does
not silently select a family.

The fallback rules, in order, assign:

- Portrait orientation: `["portrait"]`.
- Aspect ratio at least 2: `["wide", "wide-center"]`.
- Aspect ratio at least 1: `["standard", "standard-left", "standard-right"]`.

Square displays therefore use the standard family. Uniform display scaling and
changes to menu bars or Docks do not change classification. Rotation can change
it. Personal rules can use other aspect-ratio boundaries, identifiers, names,
positions, or other available attributes.

## Selection lifecycle

Display policies are loaded automatically at startup and reevaluated when a
display appears, its matching attributes change, or the rule file is reloaded.
This does not require enabling automatic window-rule application.

The first matching personal rule with a `layouts` action supplies the complete
family; otherwise a built-in fallback supplies it. Families are not merged.
A selector-only rule or a rule that only requests a current `layout` does not
claim the family. Invalid policy configuration retains the last valid policy.

A newly managed display starts with the first family member. A policy update
retains its active selection if still available, otherwise uses the new first
member. Manual `layout use` and `layout next` change the selection, not the
policy or definitions. Merely reevaluating a policy does not reset a valid
selection.

Snapshot recovery selects a saved layout only if it remains available. An
explicit layout action in an applied rule set can subsequently select another
available member. Neither snapshots nor selection-only actions redefine the
family. See [recovery](recovery.md) for startup ordering.

Changing the active definition or selection reassigns all placed windows on that
display according to [panels](panels.md), preserving independent Space occupancy.
A change affecting a hidden Space is applied when that Space is shown, without
switching Spaces to perform it.
