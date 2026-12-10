---
updated: 2026-12-10
branch: main
history: [2026-12-10-gmail-rest-api-with-desktop-oauth, 2026-12-10-tauri-shell-over-core-crate, 2026-12-10-cache-by-history-id]
plan: docs/PLAN.md
---

# Handoff

Current development state, written so a different person or coding agent can continue without the
previous conversation. Overwrite it at each handoff (git keeps earlier versions). Durable decisions
go to `docs/history/`, not here.

## Goal
Deliver what [SPEC.md](SPEC.md) specifies. Milestone M1: connect Gmail accounts, combined list, read and
triage. The code for M1 exists; what is left is the first run against real Gmail.

## Constraints
- Requirements and criteria are in [SPEC.md](SPEC.md); design in [ARCHITECTURE.md](ARCHITECTURE.md).
- Tests never call Google. Real sign-in needs the owner's own Google Cloud OAuth client, which only the
  owner can create (README, "Connect Gmail").

## State
- [verified] Core (`crates/core`): sign-in flow, token renewal, combined paged list, conversation
  parsing, HTML sanitizing, actions, cache. Checked against the stand-in server by `pnpm rust:test`.
- [verified] Front end on sample data in a browser at 900 x 600 and 1440 x 900: list, reader, narrow
  layout, Accounts dialog, first-run state, expired sign-in banner, refused action undone with a notice.
- [verified] The window builds (`pnpm app:build`).
- [unverified] Anything against real Gmail: SPEC AC12 and the window part of AC6 (PLAN T1 to T4).
- [unknown] Whether Gmail moves a conversation's history id on every change made elsewhere (PLAN T2).

## Done since last handoff
- Project created; research, specification, architecture, core, shell, front end, tests and documents.

## In progress
- Nothing.

## Working tree
- Branch `main`; clean after the initial commit.

## Next steps
1. Owner: create the OAuth client and connect accounts (README, "Connect Gmail").
2. PLAN T1 to T4 with real accounts; fix what they show; tick AC12 and the window part of AC6.
3. Agree the M2 requirements (writing mail, attachments) with the owner and add them to SPEC.

## Blockers and open questions
- The owner's Google Cloud project and OAuth client are needed before any real-mail check.
- Open questions are listed in [PLAN.md](PLAN.md).

## Relevant files and records
- Plan: [PLAN.md](PLAN.md). Specification: [SPEC.md](SPEC.md). Architecture: [ARCHITECTURE.md](ARCHITECTURE.md). History: [history/INDEX.md](history/INDEX.md).
- Security notes: [security.md](security.md). Design notes: [DESIGN.md](DESIGN.md).

## Run and verify
Commands are listed under Commands in [../AGENTS.md](../AGENTS.md); they are not repeated here.
Last verification run: 2026-12-10, `pnpm verify`.

## Gotchas
- Futures returned by `MailService` must stay `Send` (Tauri commands need it). Closures that borrow inside
  `stream::iter(..).map(..)` or `join_all(iter.map(..))` break this with "FnOnce is not general enough";
  build the list of futures in a plain loop first. Only `cargo check -p mailroom` shows the error.
- `rustfmt` and `prettier` rewrite files; run `cargo fmt --all` and `pnpm format` before `pnpm verify`.
