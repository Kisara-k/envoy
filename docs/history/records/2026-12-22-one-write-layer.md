---
id: 2026-12-22-one-write-layer
title: DigestService owns every change and its side effects
date: 2026-12-22
kind: decision
summary: Read-only and autostart move from the shell into the service; settings save by field; a data-changed event; other processes are noticed.
tags: [architecture, settings, events]
decided-by: agent
related: [2026-12-15-read-only-mode, 2026-12-10-tauri-shell-over-core-crate, 2026-12-22-track-and-undo]
---

# DigestService owns every change and its side effects

## Context
The window, the Assistant, Franziska and the command line will all change Envoy's state. On
2026-12-22 the shell's `save_settings` command applied read-only mode and autostart itself, the
settings screen saved the whole settings object, nothing told the window that data had changed, and
the command line wrote the same database from a second process.

## Decision
The agent chose, to give every caller the same effect and the journal one place to record:
- `DigestService` takes a `Host` (set read-only, set autostart, report what changed). The shell's host
  drives `MailService`, `Link`, the autostart entry and the event `envoy://data-changed`.
- Settings are saved by field, so a save never overwrites a field changed elsewhere.
- Every write takes a change context (who, which request) and is recorded before it is written.
- The running app compares SQLite's `data_version` once a minute and when its window is shown; when
  another process wrote, it applies read-only and autostart again and tells the window.

This keeps the 2026-12-15 read-only decision: `MailService` and `Link` still refuse by themselves; only
the place that copies the setting into them moves.

## Alternatives considered
- Repeat the side effects in each caller: the command line already showed how one gets forgotten.
- Send the command line's changes through the running app: needs the connection first, and keys
  cannot travel that way.
- Watch the database file: `data_version` is the native way and needs no watcher.

## Evidence
Verified in code 2026-12-22 (commit `a8dde5d`): `src-tauri/src/digest_commands.rs::save_settings`,
`src/app/digest/Settings.tsx` (`api.saveSettings(draft)`), `crates/cli/src/main.rs` (`profile`).

## Consequences
SPEC R37, AC31. Up to a minute can pass before a change by the command line takes effect in the
running app; for read-only mode switched on from the command line that delay is an open risk.
