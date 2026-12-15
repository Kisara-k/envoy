---
id: 2026-12-15-model-engines-and-no-shared-service
title: Three model engines in Envoy; no shared model service across apps
date: 2026-12-15
kind: decision
summary: Envoy reaches a model through the owner's Claude Code sign-in by default, or an OpenAI-compatible endpoint (OpenRouter, Ollama), or an Anthropic key; model access stays one small module per app, with Ollama and OpenRouter themselves as the shared services.
tags: [models, subscription, openrouter, ollama, shared-services, speech]
decided-by: agent
related: [2026-12-15-fixed-pipeline-with-two-model-steps]
---

# Three model engines in Envoy; no shared model service across apps

## Context
The owner said on 2026-12-15: do not store an Anthropic key, authenticate through the subscription;
and, "if appropriate", build a shared service for OpenRouter or Ollama for Envoy and the other apps
(Engram, Franziska), asking also whether the Claude SDK, and later Whisper and text-to-speech,
should be shared or per app. The owner's words chose the plan sign-in over a stored Anthropic key; the
three engines (including the OpenAI-compatible and Anthropic key alternatives), and what to share, are
the agent's choices.
This supersedes the "Anthropic only, no second provider" part of the fixed-pipeline record.

## Decision
- Envoy has three engines behind `llm::Client`: Claude plan (default), OpenAI-compatible endpoint,
  Anthropic API key.
- The plan is used only by starting the owner's installed, unmodified Claude Code program once per
  request (`claude -p` with no tools and a JSON schema). Envoy never performs or stores the sign-in.
- No shared model service and, for now, no shared library. Each app keeps one small module for its
  model calls.
- Speech (Whisper, text-to-speech) stays in the app that needs it, in-process, with model files in the
  shared data folder once a second app wants the same ones.

Correction (2026-12-15): first recorded as the owner's decision; the owner's words did not make this choice, so it is the agent's.

## Alternatives considered
- Signing in to claude.ai inside Envoy, or reusing the plan token against the API: not permitted.
  Anthropic's terms keep plan sign-in for Claude Code and its own apps.
- A local service that serves the plan to all apps as an OpenAI-compatible endpoint (the CLIProxyAPI
  pattern): this is the routing the terms forbid, and one more process to keep alive.
- The Claude Agent SDK in each app: it is the same Claude Code program with a Python or TypeScript
  wrapper. Envoy and Engram are Rust and need one question and one answer, so starting the program
  directly is less code. agent-desk, which needs the whole agent loop, rightly uses the SDK.
- A gateway such as LiteLLM in `Services/`: it earns its place with several users, budgets per key and
  fallbacks. Here Ollama already is the local shared service (one process, one model store, an
  OpenAI-compatible address) and OpenRouter the hosted one; a gateway in front adds a process and
  nothing the apps use.
- A shared Rust library for the OpenAI-compatible client: three apps now speak that format, but in three
  shapes (Engram streams text, Franziska streams with tool calls, Envoy asks once for JSON by schema).
  The common part is about a hundred lines of HTTP. Worth doing when two of them need the same shape or
  the Claude Code runner is wanted by a second app; then it goes to `Libraries/`.
- A shared speech service: only when a second app needs speech and the model is too large to load twice.

## Evidence
- verified 2026-12-15: code.claude.com/docs/en/legal-and-compliance: sign-in by plan "is designed to
  support ordinary use of Claude Code and other native Anthropic applications"; developers of products,
  "including those using the Agent SDK, should use API key authentication"; third-party developers may
  not "route requests through Free, Pro, Max, or Ultra plan credentials on behalf of their users".
  The page does not mention personal scripting with `claude -p`; treating one owner's own use of the
  unmodified program as ordinary use is the agent's reading, not a statement by Anthropic.
- verified: `claude --help` 2.1.330 lists `--tools ""`, `--json-schema`, `--setting-sources`,
  `--strict-mcp-config`, `--no-session-persistence`; the authentication page says `--bare` ignores the
  plan sign-in and an API key in the environment wins in `-p` mode, hence the removed variables.
- verified: one live request through `llm::Client::ClaudeCode` returned the schema's JSON in 2.7 s
  (`cargo test -p envoy-digest --lib -- --ignored`). It ran from a shell inside a Claude Code session,
  so a run from the built app on its own is still to be seen.
- verified by survey of the repositories: Engram and Franziska each have an OpenAI-compatible
  `ChatProvider`; agent-desk uses the Agent SDK on the plan; only Franziska has speech (sherpa-onnx,
  in-process, about 110 MB of models).
- unknown: quality of judging and briefs on small local models; Ollama's handling of the judge schema.

## Consequences
- Envoy needs no key by default; the cost shown is zero on the plan and "unknown" on an endpoint.
- Plan limits, not money, bound a day's use; the judge limit in Settings still applies.
- If Envoy is ever given to someone else, the plan engine is theirs to sign in to, or they use a key.
