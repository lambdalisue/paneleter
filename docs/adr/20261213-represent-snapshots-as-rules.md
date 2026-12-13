# Represent snapshots as captured rule sets

Status: Superseded by [Normalize separate placement sources into shared rules](20261213-normalize-placement-sources.md)

## Decision

Represent a snapshot with the same rule-set model used for handwritten placement
rules. Capturing an arrangement generates precise selectors and placement actions;
applying it uses the ordinary rule executor. Storage and startup policies select
rule sets without introducing a second placement model.

## Alternatives considered

- Maintain separate snapshot records and restoration logic. Matching and
  placement semantics would diverge despite expressing the same instructions.
- Convert snapshots only when applying them. Persisted snapshots would still
  require a separate schema and could not directly be read as ordinary rules.

## Consequences

- Captured and handwritten rules share selector and action extensions.
- Snapshot capture/save/restore commands are conveniences over rule sets.
- Captured rules affect matching windows through ordinary rule semantics.
- Existing snapshot records need read compatibility during migration.

## Context

A snapshot expresses placement instructions with more specific window selectors.
Treating it as a separate kind of state misrepresented that relationship and
introduced separate application behaviour.
