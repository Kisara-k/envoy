---
id: 2026-12-22-track-and-undo
title: Changes to sources, interests, marks and settings are recorded and can be undone
date: 2026-12-22
kind: decision
summary: A journal next to envoy.db records each change with before and after; undo by change or request; a removed source keeps its stories for seven days.
tags: [history, undo, sources, settings]
decided-by: owner
owner-words: "changes in memory and state for the user should also be tracked" (2026-12-22)
related: [2026-12-22-assistant-does-the-work, 2026-12-22-one-write-layer]
---

# Changes to sources, interests, marks and settings are recorded and can be undone

## Context
An Assistant that changes sources and settings without a question needs a way back. The owner also
said: "undo should be easily possible as well" (2026-12-22). Envoy had no record of changes, and
removing a source deleted its collected stories at once.

## Decision
Every change the owner, the Assistant or Franziska makes to Envoy's own state is recorded and can be
undone alone or with its request.

The agent chose how, and these are not the owner's decisions:
- The shared `agent-kit` journal in `history.db` next to `envoy.db`. Recorded: sources (added,
  changed, switched, removed), the profile (as text, with versions), settings, marks, importance,
  opportunity status and view filters. Never keys. Not recorded: what Envoy collects and judges by
  itself, briefs, counters, the last-seen time.
- A removed source is only marked and hidden; it and its stories are deleted by the tidy after seven
  days. Undo within that time brings both back. Later, and for a mail or WhatsApp source that was
  switched off (its items are deleted at once, as the mail rules require), undo restores the source and
  says the stories will be collected again.
- An instruction, and any operation touching several rows, is one request.
- Changes made in Gmail or WhatsApp are not recorded and not undone.

## Alternatives considered
- Delete at once and collect again on undo: simpler, but undo would silently lose saved stories, marks
  and stories no longer in the feed.
- Keep removed sources for good: collected text would never go away.
- Envoy's own change table: the shared journal already has merge, requests and erase.

## Evidence
Reported: `agent-kit` `docs/INTERFACES.md` section 3. Verified in code 2026-12-22:
`store.rs::delete_source` deletes items with the source.

## Consequences
SPEC S14, R32, AC32. Migration 3 adds `sources.removed_ms`. Open risks, none accepted by the owner:
the window and the command line both write the journal, which the library has done from one process
only; undo does not reach Gmail, WhatsApp or the items of a private source that was switched off.
