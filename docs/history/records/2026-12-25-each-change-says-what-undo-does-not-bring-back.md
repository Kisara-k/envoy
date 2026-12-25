---
id: 2026-12-25-each-change-says-what-undo-does-not-bring-back
title: Each change says what undo does not bring back
date: 2026-12-25
kind: decision
summary: The promise that every change can be undone was false; one function now decides how far undo goes, and every text follows from it.
tags: [history, undo, assistant, ui]
decided-by: agent
related: [2026-12-22-track-and-undo, 2026-12-22-assistant-does-the-work]
---

# Each change says what undo does not bring back

## Context
The Assistant page said "Every change can be undone." The record of changes allowed for losses from the
start ([track and undo](2026-12-22-track-and-undo.md)), but only the undo itself knew them, and told them
afterwards. The row, the page, the Assistant's instructions and Franziska's description promised more.

## Decision
The agent's choice, not reviewed by the owner. `reach` in `crates/digest/src/history.rs` decides how far
undoing a change goes, as things are now. Undo refuses by it, and every listed change carries it.

| Change | What undo brings back |
|---|---|
| Source added, public source changed or switched; profile; other settings; mark, importance, status; filter; an undo | All |
| Public source removed | The source, and for seven days its stories |
| Mail or WhatsApp source switched off, or WhatsApp groups left out | The setting; what was collected is deleted for good (R17) |
| Mail or WhatsApp source switched on, or groups included | The setting; undo itself deletes what was collected |
| Days stories are kept, lowered | The setting; stories deleted because of it stay gone |
| A story's mark after the story was deleted; a source whose account was removed | Nothing; the row gives the reason |
| Text erased for good, also in changes that held the same text | Nothing, on purpose |

Collecting, writing the brief (which replaces that day's) and erasing are not recorded changes and have no undo.

## Alternatives considered
- Only softening the page's sentence: the rows would still offer an Undo that fails or loses something.
- Rules in the window: the Assistant and Franziska would need them again, and they would drift.
- Keeping what was collected from mail or WhatsApp for some days, as for a public source: the owner's
  switch-off must take message text away at once (R17, `security.md`).

## Evidence
Verified: `cargo test -p envoy-digest --test history` (`each_change_says_what_undo_does_not_bring_back`
failed before the change and passes after it).

## Consequences
A new kind of change, or a new loss, is added to `reach`, and the texts follow.
