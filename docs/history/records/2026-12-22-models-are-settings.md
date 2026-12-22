---
id: 2026-12-22-models-are-settings
title: Models are user presets through the shared library; the three engines go
date: 2026-12-22
kind: decision
summary: No model, provider or price is built into Envoy; tasks use shared presets (Claude, OpenRouter, Ollama) through the agent-kit library.
tags: [models, settings, shared-services, llm]
decided-by: owner
owner-words: "Models must not be hard-coded parts of the application, but user settings." (2026-12-22)
supersedes: [2026-12-15-model-engines-and-no-shared-service]
related: [2026-12-22-assistant-does-the-work, 2026-12-15-fixed-pipeline-with-two-model-steps]
---

# Models are user presets through the shared library; the three engines go

## Context
Envoy had three engines behind `llm::Client`, two model names as settings defaults and a price table.
The 2026-12-15 record, an agent's choice, decided against a shared library "for now" and named the
condition for one: a second application wanting the same shape or the Claude Code runner. Engram now
uses the shared `agent-kit` library for exactly that, and the owner's words above rule out built-in
model names.

## Decision
Presets (Quick, Standard, Deep and the owner's own) are stored in the shared folder and edited on a
Models page that lists every task. This supersedes the earlier record's engines and its "no shared
library"; its reading of the subscription terms and its choice against a shared model service (one
more program to keep running) still stand, since the library is built into each application.

The agent chose, and these are not the owner's decisions:
- `llm.rs` is replaced by one seam, `ai::Model`, over `agent-kit` models; tests use a scripted model.
- Tasks and starting presets: Judge items and Judge mail and messages at Quick, Write the brief at
  Deep, Assistant at Standard. The backbone plan starts the brief at Standard; Deep was chosen because
  the brief was written by the strongest model until now.
- The settings `engine`, `endpoint`, `judge_model`, `brief_model`, the Anthropic-key engine, both model
  keys and the price table are removed without migration code. A brief states tokens and what it ran
  on; Envoy estimates no cost.
- The library is copied to `crates/agent-kit` and follows Envoy's `rusqlite` 0.43.
- A scheduled brief that cannot be judged or written is saved as an unjudged list that says so.

## Alternatives considered
- Keep `llm.rs` and add presets on top: two ways to reach a model, and the price table stays.
- Keep the Anthropic API key engine: not one of the three providers the owner named.
- Keep a price table for known models: a built-in fact about models, which the owner ruled out.

## Evidence
Reported: `agent-kit` `docs/INTERFACES.md` and `CHANGELOG.md` 0.1.1 (Claude Code 2.1.330 with the
isolation flags keeps the subscription sign-in and returns fixed-form output; `rusqlite` range 0.37
to 0.43). Verified 2026-12-22: Envoy's `Cargo.lock` holds `rusqlite` 0.43.0 and `reqwest` 0.12 and 0.13.

## Consequences
SPEC R28 replaced in place, R21, R22 and N5 refined, AC27 withdrawn, AC29 and AC30 added. Open risks,
none accepted by the owner: the money bound of N5 is gone; the Claude provider starts one program per
request, so a day of judging is many starts; OpenRouter and Ollama are checked only by the library's
tests against stand-ins.
