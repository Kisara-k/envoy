---
id: 2026-12-24-library-values-everywhere
title: The shared libraries' look applies unchanged in Envoy
date: 2026-12-24
kind: decision
summary: Envoy no longer sets theme-kit values or restyles its classes, and the shared Models page keeps the look of agent-kit.
tags: [ui, design, theme, shared-library]
decided-by: owner
owner-words: "Keep the library as is and consistently apply it to all applications." (2026-12-24)
related: [2026-12-22-no-gray-fill, 2026-12-24-appearance-from-theme-kit]
---

# The shared libraries' look applies unchanged in Envoy

## Context
Envoy set some of the kit's values itself and restyled some of its classes, so the same control looked different
here. On the Models page the owner said: "give the models page the shared controls as well" (2026-12-24).

## Decision
Which styles count as restyling is the agent's reading:

| What | Before | Now | Why |
|---|---|---|---|
| Buttons, fields, checkboxes and segmented choices of the Assistant and the ask bar | Accent tinted | The kit's fills | An agent's extension of [no gray fill](2026-12-22-no-gray-fill.md) |
| Panels, top bar, ask bar | Soft shadow | The kit's hairline only | No other application has it |
| Dialogs | 16 px padding | The kit's 24 px and height limit | Same dialog everywhere |
| Large text boxes, tags | Own corners and padding, lighter text | The kit's | Same control everywhere |
| Models page | Restyled by `models.css` | agent-kit 0.2.0, drawn with the kit's controls | Same page everywhere |

Kept: the newest request card is tinted with the accent, as the owner asked, and so are the Assistant's other cards
and wells, which are Envoy's own parts. Pressed and current icon buttons keep an accent fill, because the kit has no
such state.

## Consequences
A different look for a control is a change in the library, not in Envoy.
