---
updated: 2026-12-22
branch: main
history: [2026-12-15-mail-client-becomes-digest-app, 2026-12-15-fixed-pipeline-with-two-model-steps, 2026-12-15-social-sources-through-official-apis, 2026-12-15-whatsapp-as-a-linked-device, 2026-12-15-model-engines-and-no-shared-service]
plan: docs/PLAN.md
---

# Handoff

Current development state, written so a different person or coding agent can continue without the
previous conversation. Overwrite it at each handoff (git keeps earlier versions). Durable decisions
go to `docs/history/`, not here.

## Goal
Deliver what [SPEC.md](SPEC.md) specifies. The mail client Mailroom became the digest app Envoy on
2026-12-15. Milestone M2 (sources, judging, daily brief, opportunities, mail insight, background runs,
views) is built and checked against stand-ins, and so is the WhatsApp link with the Inbox; what is left is
the first run against real services and a real phone.

## Constraints
- Requirements and criteria are in [SPEC.md](SPEC.md); design in [ARCHITECTURE.md](ARCHITECTURE.md).
- Tests never call Google, a source or a model. Real use needs things only the owner can supply: an
  model engine (default: Claude Code signed in with the owner's plan; no key), optionally X and Reddit keys, and for mail a Google Cloud OAuth client.
- A real model request costs the owner money: ask before making one.
- WhatsApp is an unofficial client against WhatsApp's terms. Only the owner links an account (it needs
  their phone). Never add automatic sending, presence or read receipts.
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
- [verified] WhatsApp: message store, chats as a source, importance and the owner's marks
  (`cargo test -p envoy-whatsapp`, `cargo test -p envoy-digest --test messages`); a new link reaches the
  pairing code against WhatsApp and unlinking removes the session (the ignored `link` test, run by hand);
  the Inbox on sample data at 1440 x 900 and 900 x 600 (rows, open chat, reply, flag, linking card).
- [verified] User guide in `docs/guide/` (2026-12-22); `pnpm guide:shots` regenerates its git-ignored
  screenshots from sample data through the installed Edge. The guide is refreshed only when the owner
  asks; ordinary UI changes leave it and the script alone.
- [unverified] WhatsApp with a real account: receiving, group names, a reply, that the phone still
  notifies and no read receipt is sent, the notification for important messages (PLAN D14).
- [unverified] Tray icon, close-to-tray, notification and autostart in the real window; a keyboard pass
  through the new views (AC11); the Mail view at 900 x 600 after the top bar changed (measured only).
- [unverified] Any real model request, so the quality and cost of a real brief (AC22, PLAN D11).
- [unverified] Reddit and X against the real services (PLAN D12); anything against real Gmail (PLAN T1-T4).

## Done since last handoff
- Renamed Mailroom to Envoy (`crates/core` is now `crates/mail`, data folder and credential service
  renamed; no real account had been connected, so nothing was migrated).
- Added `crates/digest`, `crates/cli`, the shell's digest commands, schedule tick, tray, notification and
  autostart, and five new views; rewrote SPEC, ARCHITECTURE, PLAN, security notes and README.

- Added `crates/whatsapp` (store, and the link behind the `link` feature), WhatsApp as a source, the
  Inbox view with importance marks and chat replies, a run that looks at chats as they arrive, and
  `rusqlite` 0.43 everywhere.

- Added model engines (Claude plan through Claude Code, OpenAI-compatible endpoint, Anthropic API);
  decided against a shared model service or library for now (history record).

- Added read-only mode (R29, AC28), on by default: `MailService` and `Link` refuse every Gmail change and
  WhatsApp send while it is on; the window hides the actions and the reply box. Verified by tests, on
  sample data in a browser, and the switch seen on in the rebuilt release window.

## In progress
- Nothing.

## Working tree
- Branch `main`, no remote. Clean apart from the excluded `docs_temp/`.

## Next steps
1. Owner: check Claude Code is signed in (the default engine; the owner wants plan usage, not an API
   key), write the profile in Settings (README "First brief"), add the
   suggested sources, write the first brief. Then judge AC22 and tune the prompts in
   `crates/digest/src/judge.rs` and `brief.rs` from what the brief gets wrong.
2. In the real window: check tray, close-to-tray, the notification and autostart; do the keyboard pass
   for AC11; tick AC11 and AC19.
3. Owner: link WhatsApp in the Inbox (README "WhatsApp") and work through PLAN D14; record what the
   phone shows.
4. With the owner's keys: try a Reddit and an X source (PLAN D12) and record the finding.
5. PLAN T1 to T4 with real Gmail accounts, then switch one account on under Sources.
6. M3: an MCP server on the libraries (including the chat store), a weekly review, proposing new sources.

## Blockers and open questions
- The owner's keys and accounts, as above.
- Open questions are listed in [PLAN.md](PLAN.md).

## Relevant files and records
- Plan: [PLAN.md](PLAN.md). Specification: [SPEC.md](SPEC.md). Architecture: [ARCHITECTURE.md](ARCHITECTURE.md). History: [history/INDEX.md](history/INDEX.md).
- Security notes: [security.md](security.md). Design notes: [DESIGN.md](DESIGN.md).

## Run and verify
Commands are listed under Commands in [../AGENTS.md](../AGENTS.md); they are not repeated here.
Last verification run: 2026-12-15, `pnpm verify` (passed) and `pnpm app:build` (built), after read-only mode.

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
- `envoy-whatsapp` and `envoy-digest` must use the same `rusqlite` as `whatsapp-rust`'s storage crate
  (one `libsqlite3-sys` per build); a mismatch fails at dependency resolution, not at compile time.
- Newer browsers return a promise from `scrollIntoView`; an effect that returns it crashes React on
  unmount. Wrap such calls in braces.
- The link test needs the network and is `#[ignore]`: run it with `--features link -- --ignored`.
- `claude -p` needs `--tools ""` for no tools; `--bare` would skip the plan sign-in and need an API key.
- The arXiv feed is empty for part of each day; "ok, 0 stories" is not a fault.
