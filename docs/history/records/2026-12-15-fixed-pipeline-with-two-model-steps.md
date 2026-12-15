---
id: 2026-12-15-fixed-pipeline-with-two-model-steps
title: A fixed pipeline with two model steps, not a browsing agent
date: 2026-12-15
kind: decision
summary: Envoy collects, merges, judges and composes in fixed code; the model judges batches and writes the brief as JSON, has no tools, and never supplies a link.
tags: [architecture, llm, security]
decided-by: agent
related: [2026-12-15-mail-client-becomes-digest-app]
---

# A fixed pipeline with two model steps, not a browsing agent

## Context
The owner asked for "an agentic thing that gets insight from mails" and a digest of feeds, and gave notes
proposing two lanes (knowledge, opportunities), feedback signals and verified opportunity facts, all
explicitly as direction only. The app reads text written by strangers (web pages, mail) and holds mail
credentials, and its running cost falls on one person.

## Decision
A run is code from end to end: collect per source without a model, merge the same story from several
sources, judge new stories in batches with a small model, shortlist per lane in code, fetch the
shortlisted pages in code, compose one brief with one request to a strong model, then enforce limits and
links in code. The model has no tools. It answers with JSON that names stories by their stored id.
Anything it names that was not offered is dropped, every link comes from the stored item, and web and
mail addresses are removed from its words. An opportunity's deadline counts as read on its page only when
the words the model quotes are found in the page text Envoy fetched. Mail is a third lane, collected only
from accounts the owner switched on; links inside mail are never fetched.

Only Anthropic's Messages API is supported, over plain HTTP with structured output; there is no provider
abstraction, and tests use a stand-in HTTP server for the API rather than a trait.

## Alternatives considered
- An agent with search, fetch and mail tools that decides what to read: flexible, but every hostile page
  or message would be able to steer what it fetches and does, cost per day would be unbounded and
  unpredictable, and results could not be tested against a stand-in. Rejected.
- One model step that reads everything and writes the brief: simple, but the strong model would read
  hundreds of stories a day. Judging first with a small model keeps a day under the cost bound in SPEC N5.
- A model-agnostic interface (OpenAI-compatible endpoint, local models): the owner uses Claude, structured
  output and refusal handling differ per provider, and nothing needs a second provider yet.
- Embeddings for merging the same story: link and title likeness catch most repeats at no cost; revisit if
  the brief shows repeats.

## Evidence
- reported: the pipeline shape (collect, merge, score, enrich, brief) is the one used by the comparable
  projects read on 2026-12-15 (github.com/Thysrael/Horizon, github.com/finaldie/auto-news).
- verified: `cargo test -p envoy-digest` covers the limits, the dropped ids, links taken from items, the
  quoted-deadline check and mail staying out of requests while its account is off (2026-12-15).
- unknown: how good the briefs are on real sources. No real model request has been made yet (PLAN D11).

## Consequences
- A design review (architecture-critic agent, 2026-12-15) changed the first draft: an operating-system
  file lock replaced a lock table, a failed brief backs off and stops after three attempts, a batch the
  model declines is split until the offending story stands alone, mail is judged in requests of its own,
  and the judging limit is per day rather than per run.
- Envoy cannot discover sources or follow links on its own. Proposing new sources is planned for M3 as a
  separate, owner-approved step.
