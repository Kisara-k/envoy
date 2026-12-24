---
id: 2026-12-24-appearance-from-theme-kit
title: Appearance, controls, tooltips and toasts come from the shared theme-kit
date: 2026-12-24
kind: decision
summary: Settings has the shared Appearance section and every view is drawn from the kit's tokens, dark and light; Envoy keeps only the values and layouts that are its own.
tags: [ui, design, settings, theme, shared-library]
decided-by: agent
---

# Appearance, controls, tooltips and toasts come from the shared theme-kit

## Context
Envoy had one fixed dark look with its own colors, switches, tabs, list boxes, hover boxes and notices. The owner
approved the change as a whole for their applications: "Then take these into the library and make the changes in
the other applications as well." (2026-12-24). The choices below are the agent's.

## Decision
- The kit is copied in and not edited. `theme-kit.json` starts Envoy as it looked: dark, mint on deep green.
- Appearance stands in Settings outside the form, because it applies at once and the form waits for Save.
- The rule of [no gray fill](2026-12-22-no-gray-fill.md) stays: the Assistant's areas set the kit's fill tokens to
  mixes of the accent, so it holds for every accent and in light mode.
- The settings file is in `%APPDATA%\envoy`, or in `ENVOY_HOME` when that is set.
- The explanations of the four limits in Settings are written beside the fields instead of in a hover box.

## Alternatives considered
- The kit's `Dialog` instead of the browser's modal `<dialog>`: the existing dialogs already keep focus and close
  with Escape. The kit's tooltips lie below them, so they are lifted while one is open.
- Replacing the shared Models page's list boxes: that page is a copy of agent-kit and is not edited. They are
  drawn like the kit's by stylesheet.

## Evidence
See the state in [HANDOFF.md](../../HANDOFF.md).

## Consequences
- Fixes to controls belong in the library and arrive by syncing.
- The kit switches on `serde_json`'s `preserve_order` for the whole workspace: keys in newly stored JSON keep the
  order they were written in. Comparisons do not depend on it.
- In the browser on sample data, choosing another appearance does not restyle the page.
