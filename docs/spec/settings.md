# Settings window

The settings window edits Paneleter's configuration while it runs. It opens from
the menu bar item, when the app is opened again, and with `paneleter settings`.
Closing it leaves Paneleter running.

## Files stay the source of truth

The window reads and writes the same files described in
[daemon configuration](daemon-config.md), the [layout file](layout-file.md),
the [hotkey file](hotkey-file.md) and the [rule file](rules.md). Nothing is
kept anywhere else, so a person can keep editing those files by hand.

A change made in the window is saved at once and takes effect at once; there is
no separate apply step and no restart. The window rewrites only the values a
person changed in it. Comments, the order of entries, and entries it does not
show are kept.

A file changed on disk while the window is open is read again. A file that is
not valid is shown with its error, and the window does not write to it until it
is valid again, so a hand edit in progress is never overwritten.

## What it covers

- **General**: opening at login, Accessibility permission, placement
  indicators, and what happens when Paneleter opens: the snapshot to restore,
  how often to save, and whether to apply window rules.
- **Layouts**: the built-in and personal layouts, their column and row weights,
  panel aliases, gaps, and whether focus and movement cross to the neighboring
  display.
- **Displays**: the connected displays as they are arranged, the layouts each
  one uses, and the rule those layouts come from. A display can be given layouts
  of its own, which adds a display rule for it alone.
- **Display rules**: every display rule, in order. A rule's conditions can use
  any display attribute and comparison of the rule format. The built-in rules
  that apply when none fits are shown too; they cannot be changed, but each can
  be copied into the personal rules.
- **Window rules**: every window rule, in order. A rule's conditions can use any
  window attribute and comparison of the rule format, and its destination is a
  display rule and a panel.
- **Hotkeys**: the activation key, one modifier or a combination, and every
  shortcut, each recorded on its own.
- **Borders**: the placement border settings.
- **Snapshots**: saving, restoring and deleting named snapshots.
- **About**: the running version, the configuration folder, and links to the
  project.

Rule editors show what each rule matches among the connected displays and open
windows, and can start a rule from one of them. The same rule written by hand
and written in the window are the same rule; neither has features the other
lacks.
