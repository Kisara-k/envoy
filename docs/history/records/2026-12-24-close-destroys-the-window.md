---
id: 2026-12-24-close-destroys-the-window
title: Closing to the notification area destroys the window
date: 2026-12-24
kind: decision
summary: The window and its WebView exist only while wanted; with unsaved text the window is hidden instead, so nothing typed is lost or written to disk.
tags: [window, tray, memory, lifecycle]
decided-by: agent
---

# Closing to the notification area destroys the window

## Context
Reported by the coordinating session: closed to the tray, Envoy used 157 MB, 6 MB of it its own process and
the rest WebView2. The task was to destroy the window on close and to add `--quit`, without losing work
in progress silently. How to treat unsaved text was left to the agent.

## Decision
Closing destroys the window; opening creates it again from `tauri.conf.json`. Runs, requests and answers
live in the process and are read again. The page last shown is kept in the WebView's local storage. While
something typed is not sent or saved, an undo waits for a choice or a sign-in waits, closing only hides the
window. Reason: nothing is lost, and no draft (some are keys) is written to disk.

## Alternatives considered
- Save drafts to disk: stores keys and message text, and needs every form to restore itself.
- Ask before closing: a dialog at every close with a half-typed line.

## Evidence
Verified: unit tests in `src-tauri/src/lifecycle.rs` and `src/core/unsaved.test.ts`. The memory after closing
was not measured with this change.

## Consequences
- With a forgotten draft the WebView stays in memory until a close without one.
- Search text, chosen tabs, the open conversation and a source's trial result are lost on closing.
- A new start also opens on the page last shown, no longer always on Today.
- The shared Models page does not report its forms: typing there counts as unsaved until a change is stored,
  and storing one form clears it for all.
