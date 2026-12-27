---
id: 2026-12-27-density-font-text-size-and-zoom
title: Density, font, text size and zoom reach every view
date: 2026-12-27
kind: decision
summary: Spacing follows the kit's scale, bars and rows shrink in compact, titles use the kit's roles, and the window zooms through the web view.
tags: [ui, design, settings, theme, shared-library]
decided-by: agent
related: [2026-12-24-appearance-from-theme-kit, 2026-12-24-library-values-everywhere]
---

# Density, font, text size and zoom reach every view

## Context
The owner asked for scaling through the web view and for the font and its size as settings, in every application that
uses theme-kit: "Implement this native web view scaling as well and expose the font family and relevant size or scale
settings for fonts as well." (2026-12-27). theme-kit 5.2.0 has the settings. How Envoy follows them, below, is the
agent's choice.

## Decision

| What | Before | Now | Why |
|---|---|---|---|
| Gaps, padding, margins | About 216 px values | The nearest step of `--ui-space-...`; changes of 1 to 2 px | Density moves the steps |
| Left edges of rows | 12 px (sources, keys) and 14 px (stories, messages, changes) | 12 px | Both round to the same step |
| Heights of top bar, ask bar, rows | Fixed px | `--app-...-height`, 4 to 8 px lower in compact | Bars follow density |
| Buttons beside the ask bar's text | 32 px | The kit's control height, 30 px | Same control everywhere |
| Names of the mail list, open conversation, empty states | 17, 18 and 20 px | `section`, 17 px | Parts of one view, so one role |
| Labels over lists | 12 px | `group`, 11 px | Same as in the Appearance settings |
| Title of the linking card | 14 px | `card`, 13 px | Same role as other cards |
| Number fields in Settings | 180 px wide | Grow with the text size | At 130% the number was cut |
| Top bar under 720 px | Never that narrow | Without the name, search on its own line | At 150% zoom and 900 px the Settings button left the window |

Kept: content has its own sizes (headline, story titles, requests, bubbles), and the frame with a sender's HTML
follows only the zoom.

## Alternatives considered
- A larger minimum window at a high zoom: a second rule for the window's size in Rust, and no help on a small screen.
- The `page` role for an open conversation: 22 px beside a 17 px list, and long subjects would take more lines.

## Evidence
See the state in [HANDOFF.md](../../HANDOFF.md).
