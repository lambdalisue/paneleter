# Write paneleter in Rust

Status: Accepted

## Context

paneleter starts on macOS but is meant for Windows and Linux too. A
language native to one system, such as Swift, would make the first platform
easy and the others hard.

## Decision

paneleter is written in Rust, the core and every platform layer alike.

## Alternatives considered

- Swift for macOS, another language elsewhere. The core would be written
  twice, against the decision to keep it in one place.

## Consequences

- One core is shared by every platform.
- System APIs are reached through bindings (Objective-C and Core Foundation
  on macOS, Win32 on Windows), and some wrappers have to be written by hand.
