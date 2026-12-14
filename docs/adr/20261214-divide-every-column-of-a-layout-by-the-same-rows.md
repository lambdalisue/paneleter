# Divide every column of a layout by the same rows

Status: Accepted; supersedes [Define layouts as weighted columns](20261213-define-layouts-as-weighted-columns.md)

## Context

Each column of a layout had its own vertical subdivision. The arrangements that
needed it — a tall panel beside a column of short ones — already come from
downward expansion: a window alone at the top of a column extends over the
empty panels below it. The freedom added a second way to say the same thing,
and made layouts harder to read, number and edit.

## Decision

A layout is a set of weighted columns and a set of weighted rows. Every column
is divided by the same rows, so each column and row meet in exactly one panel.

## Alternatives considered

- Keep a separate vertical subdivision per column. It only duplicates what
  downward expansion already gives, at the cost of a harder model.
- A shared fine-grained grid with panels spanning cells. Halves, thirds and
  unequal columns again need a common resolution and cell arithmetic.

## Consequences

- A layout is fully described by two lists of ratios.
- Panels form a regular table, so numbering runs across the top row first.
- A tall panel beside short ones is reached by leaving the panels below it
  empty rather than by defining it.
- Layout files written with per-column panels no longer load.
