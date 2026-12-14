# Define layouts as weighted columns

Status: Superseded by [Divide every column of a layout by the same rows](20261214-divide-every-column-of-a-layout-by-the-same-rows.md)

## Decision

Define a layout as an ordered set of weighted columns, each containing an
ordered set of weighted panels. Panels partition their column and never span
columns or overlap other panels. Definitions are independent of displays.

## Alternatives considered

- A shared fine-grained grid for every layout. Expressing halves, thirds, and
  unequal columns requires choosing a common resolution and calculating cells.
- Arbitrary rectangles. Overlap and gaps complicate ownership, navigation, and
  automatic expansion without serving the intended familiar arrangements.
- A recursive split tree. It permits more shapes but obscures the stable columns
  along which downward expansion operates.
- Only hard-coded layouts. It prevents users from defining other proportions
  or different vertical subdivisions within a column.

## Consequences

- Equal and unequal splits are expressed directly as ratios.
- Each column may have a different vertical subdivision.
- Empty space has an unambiguous column owner; downward expansion cannot cross
  into another column.
- Arrangements requiring a panel to span columns are outside the model.

## Context

Daily use relies on a small family of arrangements: three columns with two
panels each, two columns with two panels each, and one column with three panels.
The useful variation is proportion, not arbitrary placement of rectangles.
