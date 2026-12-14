# Stay in the menu bar while running

Status: Accepted

## Decision

While paneleter runs, it shows an item in the menu bar. Its menu pauses and
resumes window management and quits paneleter.

Pausing leaves every window where it is and releases the hotkeys and the
activation key to applications, but keeps track of windows and their panels.
Resuming puts the windows back into their panels.

## Alternatives considered

- Stay invisible and control paneleter only from the command line. A person who
  wants to get windows out of the way for a moment needs a terminal for it, and
  nothing shows that paneleter is running at all.
- Quit to pause. Quitting forgets nothing on disk, but restarting has to
  recover windows by identity, which is slower and can miss windows that
  changed while it was stopped.
- Show a Dock icon. A tool that runs all day has no window to bring forward, so
  the Dock would hold a tile that does nothing when clicked.

## Consequences

- The menu bar item is the place to grow user-facing controls, such as opening
  a settings window.
- Quitting from the menu ends the process normally, so the login service does
  not restart it until the next login.
- A paused paneleter still answers status requests and still saves snapshots.

## Context

Paneleter runs as a login service with no window and no Dock icon. Holding a key
and dragging take over input, so people need a quick way to switch that off and
back on, and a visible sign that it is running.
