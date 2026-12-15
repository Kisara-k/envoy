---
updated: 2026-12-15
branch: main
history: [2026-12-15-mail-client-becomes-digest-app, 2026-12-15-fixed-pipeline-with-two-model-steps, 2026-12-15-social-sources-through-official-apis]
plan: docs/PLAN.md
---

# Handoff

Current development state, written so a different person or coding agent can continue without the
previous conversation. Overwrite it at each handoff (git keeps earlier versions). Durable decisions
go to `docs/history/`, not here.

## Goal
Deliver what [SPEC.md](SPEC.md) specifies. The mail client Mailroom became the digest app Envoy on
2026-12-15. Milestone M2 (sources, judging, daily brief, opportunities, mail insight, background runs,
views) is built and checked against stand-ins; what is left is the first run against real services.

## Constraints
- Requirements and criteria are in [SPEC.md](SPEC.md); design in [ARCHITECTURE.md](ARCHITECTURE.md).
- Tests never call Google, a source or a model. Real use needs things only the owner can supply: an
  Anthropic API key, optionally X and Reddit keys, and for mail a Google Cloud OAuth client.
- A real model request costs the owner money: ask before making one.
- `docs_temp/` holds the owner's own notes. It is excluded through `.git/info/exclude` and must never be
  committed. The owner's real interest profile belongs in app data (Settings), not in the repository.

## State
- [verified] `envoy-digest`: collectors for feeds, Hacker News, Devpost, watched pages, Reddit, X and mail;
  merging; judging; composing; limits; schedule; library queries. `pnpm verify` passed on 2026-12-15.
- [verified] `envoy-cli run` against the real starter sources on 2026-12-15: nine sources read, 92 stories
  stored, no errors, nothing judged because no key was set (development data folder).
- [verified] The window on sample data in a browser: Today, Opportunities, Library, Sources and Settings at
  1440 x 900; Today and the first-run state at 900 x 600; no horizontal overflow in any view at 900 x 600
  (measured); no console errors.
- [verified] `pnpm app:build` produces `target\release\envoy.exe`, and it starts hidden with `--hidden`
  and creates both databases.
- [unverified] Tray icon, close-to-tray, notification and autostart in the real window; a keyboard pass
  through the new views (AC11); the Mail view at 900 x 600 after the top bar changed (measured only).
- [unverified] Any real model request, so the quality and cost of a real brief (AC22, PLAN D11).
- [unverified] Reddit and X against the real services (PLAN D12); anything against real Gmail (PLAN T1-T4).

## Done since last handoff
- Renamed Mailroom to Envoy (`crates/core` is now `crates/mail`, data folder and credential service
  renamed; no real account had been connected, so nothing was migrated).
- Added `crates/digest`, `crates/cli`, the shell's digest commands, schedule tick, tray, notification and
  autostart, and five new views; rewrote SPEC, ARCHITECTURE, PLAN, security notes and README.

## In progress
- Nothing.

## Working tree
- Branch `main`, no remote. Clean apart from the excluded `docs_temp/`.

## Next steps
1. Owner: store an Anthropic key and write the profile in Settings (README "First brief"), add the
   suggested sources, write the first brief. Then judge AC22 and tune the prompts in
   `crates/digest/src/judge.rs` and `brief.rs` from what the brief gets wrong.
2. In the real window: check tray, close-to-tray, the notification and autostart; do the keyboard pass
   for AC11; tick AC11 and AC19.
3. With the owner's keys: try a Reddit and an X source (PLAN D12) and record the finding.
4. PLAN T1 to T4 with real Gmail accounts, then switch one account on under Sources.
5. M3: an MCP server on both libraries, a weekly review, proposing new sources.

## Blockers and open questions
- The owner's keys and accounts, as above.
- Open questions are listed in [PLAN.md](PLAN.md).

## Relevant files and records
- Plan: [PLAN.md](PLAN.md). Specification: [SPEC.md](SPEC.md). Architecture: [ARCHITECTURE.md](ARCHITECTURE.md). History: [history/INDEX.md](history/INDEX.md).
- Security notes: [security.md](security.md). Design notes: [DESIGN.md](DESIGN.md).

## Run and verify
Commands are listed under Commands in [../AGENTS.md](../AGENTS.md); they are not repeated here.
Last verification run: 2026-12-15, `pnpm verify` (passed) and `pnpm app:build` (built).

## Gotchas
- Futures returned by `MailService` and `DigestService` must stay `Send` (Tauri commands need it).
  Closures that borrow inside `stream::iter(..).map(..)` or `join_all(iter.map(..))` break this with
  "FnOnce is not general enough"; build the list of futures in a plain loop first. Only
  `cargo check -p envoy` shows the error.
- `rustfmt` and `prettier` rewrite files; run `cargo fmt --all` and `pnpm format` before `pnpm verify`.
- Same-story merging works on titles: test stories need titles that differ in most words, or they merge.
- The fake Gmail matches only the plain words of a search, not operators such as `in:` or `newer_than:`.
- `envoy-cli` uses the owner's real data unless `--dev` or `ENVOY_HOME` is given; the window's debug build
  always uses the development data.
- The arXiv feed is empty for part of each day; "ok, 0 stories" is not a fault.
