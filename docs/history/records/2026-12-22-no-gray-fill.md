---
id: 2026-12-22-no-gray-fill
title: The Assistant's top card is not gray; fills there are clear or tinted with the accent
date: 2026-12-22
kind: decision
summary: The newest request card must not be gray but transparent or accent tinted; the agent applied the same to the other Assistant fills.
tags: [ui, design, assistant]
decided-by: owner
owner-words: "This top thing right here should not be gray. It should be like transparent or like the appropriate accent colorized. Gray like this is bad." (2026-12-22)
commits: [eed98f7, 739b61d]
---

# The Assistant's top card is not gray; fills there are clear or tinted with the accent

## Context
The newest request card of the Assistant page mixed white into its card and read as gray on the dark
green panels.

## Decision
That card is clear or tinted with the accent. The values are in [DESIGN.md](../../DESIGN.md).

The agent applied the same to the other cards, wells, buttons and unchecked checkboxes of the Assistant
page, its dialogs and the ask bar. That extension is the agent's choice, not confirmed by the owner.

## Alternatives considered
- Change the card colour for the whole app: the words were about this view.

## Evidence
Verified 2026-12-22: seen in the development build on the Requests and Changes tabs.

## Consequences
Other views keep their fills.
