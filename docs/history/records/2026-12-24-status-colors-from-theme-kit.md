---
id: 2026-12-24-status-colors-from-theme-kit
title: Errors, warnings, success and information have the kit's colors
date: 2026-12-24
kind: decision
summary: theme-kit 5.0.0 holds one value for each color with a meaning; Envoy refers to them, and the kinds of story got their own tokens.
tags: [ui, design, theme, shared-library]
decided-by: owner
owner-words: "So those kinds of generalizations should be in the kit, and by extension applied to everywhere." (2026-12-24)
related: [2026-12-24-appearance-from-theme-kit]
---

# Errors, warnings, success and information have the kit's colors

## Context
The owner on the colors for errors and warnings: "those should be unified and editable. Don't call it red. Instead, call it like what it's
used for. ... if I think that okay, I don't really like red, I should be able to tell you to just change the
value in the that one CSS, and it's you no longer see that red thing anywhere." (2026-12-24)

## Decision
theme-kit 5.0.0 is copied in; every error, warning and information color refers to `--ui-danger`, `--ui-warning`
or `--ui-info`. The agent's choices:

| What | Before | Now | Why |
|---|---|---|---|
| Kinds of story in the Library | The information and warning colors | `--app-lane-knowledge`, `--app-lane-opportunity`, same look | They tell kinds apart and mean no warning |
| Tooltips over dialogs | Lifted by `dialog-tips.ts` | The kit does it | Fixed in the kit |
| TypeScript level | ES2021 | ES2022 | The kit's toasts use `Array.at` |

The explanations of the four limits in Settings stay beside the fields: Settings is no dialog.

## Consequences
Changing `--ui-danger-color` at the top of the kit's `tokens.css` changes every error in Envoy. Mail and the
WhatsApp code keep their own colors.
