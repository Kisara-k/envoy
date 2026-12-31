---
id: 2027-01-01-shared-parts-from-theme-kit-5-13
title: Notices, search, empty states and Undo in notifications come from theme-kit
date: 2027-01-01
kind: decision
summary: Envoy's own copies of what theme-kit 5.13.0 has are gone, and what leaves a list can be taken back from its notification.
tags: [ui, design, undo, theme, shared-library]
decided-by: agent
related: [2026-12-24-library-values-everywhere, 2026-12-22-track-and-undo]
---

# Notices, search, empty states and Undo in notifications come from theme-kit

## Context
The owner asked to update all applications to theme-kit 5.13.0 and to use discretion on what stays in each (2027-01-01).
What follows is the agent's choice.

## Decision

| What | Before | Now | Why |
|---|---|---|---|
| Banners, hidden images, missing model, link warning, sign-in and add-source errors | Six styles of Envoy's own | `.notice` | One look for a message that stays |
| Search in Mail and Library | Own field; emptying it did nothing until Enter | `<SearchField>`; emptying it shows the whole list | The kit's clear button and Escape empty the field |
| Empty states | Accent icon, two paddings | `.empty`: quiet icon, one padding | Same in every application |
| Views, dots, loading icons, one-line text | Own rules | `.nav-tabs`, `.dot`, `.spin`, `.truncate` | Copies of the kit |
| Archive, dismiss, decide, not important, clear a filter, remove a source | Gone from the list without a word | Toast with Undo | The way back was hard to find |

Kept: the Assistant's tinted cards and questions, the filter line, the account colors, placeholders while loading, and
errors inside a row or the save bar.

## Alternatives considered
- Undo for the bin with "move to inbox": it adds the inbox label and does not ask Gmail to take the conversation out of
  the bin, and one from another folder would land in the inbox.

## Consequences
Undo for the bin, removed accounts, removed keys and an unlinked WhatsApp would each need work in Rust.
