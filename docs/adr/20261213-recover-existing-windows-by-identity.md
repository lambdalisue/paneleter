# Recover existing windows by identity

Status: Accepted

## Decision

Recover placements by matching persisted window identities to currently
existing windows. Do not persist accessibility handles or reopen applications.
Keep matching and placement decisions in the pure core; the platform supplies
identities and applies frames, and the CLI owns durable storage.

## Alternatives considered

- Serialize platform handles. They belong to the old process and cannot
  identify windows after a daemon restart.
- Match only application names. Applications often have several independent
  windows, so this can restore the wrong document.
- Launch applications during recovery. Application startup and document
  reopening require a separate policy from placement recovery.

## Consequences

- A daemon restart can retain the layout of windows that remain open.
- Ambiguous or missing windows must be skipped rather than guessed.
- Named snapshots remain distinct from the automatically updated latest state.
- Rule matching can grow without adding window-system calls to the core.

## Context

Frequent daemon restarts otherwise require every window to be placed again.
The core's process-local window identifiers alone do not survive a restart.
