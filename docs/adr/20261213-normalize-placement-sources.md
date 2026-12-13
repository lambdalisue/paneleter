# Normalize separate placement sources into shared rules

Status: Accepted

Supersedes [Represent snapshots as captured rule sets](20261213-represent-snapshots-as-rules.md).

## Decision

Keep handwritten rule files and machine-managed snapshot records as separate
formats and user operations. Normalize both into the same typed selectors and
placement actions, then resolve one frozen observation before applying a batch.

## Alternatives considered

- Make snapshots use the handwritten file schema and introduce rule-capture
  commands. Sharing evaluation does not require changing the user's operations
  or forcing both sources to evolve their storage format together.
- Keep separate placement engines. Metadata matching, destination ambiguity,
  and failure behaviour would diverge for equivalent instructions.

## Consequences

- Existing snapshot save/restore and rule-application commands remain distinct.
- Conditions, orientation, precedence, and destination checks share one engine.
- Snapshot codecs can preserve stack and release information without extending
  the handwritten format for every stored field.
- Layout changes cannot change the metadata used for matching in the same batch.

## Context

A snapshot expresses precise placement rules internally. Its machine-managed
storage and the user's editable configuration still serve different purposes.
