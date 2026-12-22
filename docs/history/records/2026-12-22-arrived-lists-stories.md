---
id: 2026-12-22-arrived-lists-stories
title: "What did I miss" lists new stories, and everything for someone never away
date: 2026-12-22
kind: decision
summary: A fresh profile answered "nothing new" after a collection; with no absence everything now counts, and new public stories are listed.
tags: [assistant, views, franziska]
decided-by: agent
commits: [c986311]
---

# "What did I miss" lists new stories, and everything for someone never away

## Context
Right after a collection on a fresh profile, "what did I miss while I was away?" answered that nothing
was new. Two causes: without any absence the time counted from was the last look, which every focus
change moves; and the list held only briefs, important messages, deadlines and failing sources.

## Decision
With no absence recorded, everything counts (deadlines from today). The list also holds new stories of
public sources, newest first, without those judged not worth showing or dismissed. Reason: the question
is about what the owner has not seen, and a collection without a brief is the usual first case. R31 names
the four other kinds; adding stories goes beyond it and is the agent's choice.

## Alternatives considered
- Only fix the time: the answer stays "nothing new" until a brief exists.

## Evidence
Verified: `cargo test -p envoy-digest --test views`; in the development build the answer named the new
stories.

## Consequences
Franziska's `arrived` read has the same list.
