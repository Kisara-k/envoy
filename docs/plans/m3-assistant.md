---
status: active
milestone: M3
updated: 2026-12-22
---

# M3: instructions, undo, model presets and Franziska

Covers S13-S16, R28 (refined), R30-R37 and AC29-AC39 of [../SPEC.md](../SPEC.md), with AC16 and AC21 to
be run again. Cross-application design: `C:\Dev\Agentic\Reports\agent-backbone.md`. Shared code: the
`agent-kit` library (`C:\Dev\Agentic\Libraries\agent-kit`; contract in its `docs/INTERFACES.md`, steps
in its `CHANGELOG.md`). The same milestone is finished in Engram
(`C:\Dev\Agentic\Apps\engram\docs\plans\m4-assistant.md`); copy its shapes where this plan is silent.

## Context
Found in the code on 2026-12-22 (base `a8dde5d`):
- The brief is already a pipeline without tools: `judge.rs` and `brief.rs` build prompts and schemas,
  `service.rs::pipeline` calls `llm::Client::json`. `llm.rs` knows three engines, the model names
  (`claude-haiku-5-5`, `claude-opus-5-5` as settings defaults) and a price table.
- Writes go through `DigestService`, with three leaks: `digest_commands.rs::save_settings` applies
  read-only (to `MailService` and `Link`) and autostart in the shell, so the command line and any later
  caller miss them; `list_sources` and `pipeline` write through `sync_mail_sources`; `envoy-cli` opens
  the same `envoy.db` from a second process.
- `Settings.tsx` loads the whole settings object and saves the whole object, so it can overwrite a
  change made elsewhere. There is no "data changed" event; only `envoy://run` and `envoy://whatsapp`.
- `store.rs::delete_source` deletes the source's items at once. There is no journal.
- The shell is single-instance (a second start calls `show`) and autostarts with `--hidden`.
- `rusqlite` is locked at 0.43.0 and must match `whatsapp-rust`'s storage crate; `agent-kit` takes
  0.37 to 0.43 and follows the app. `reqwest` 0.12 and 0.13 are both already in `Cargo.lock`. Rust is
  1.100 (the library needs 1.89).
- Prior decisions: [2026-12-15-fixed-pipeline-with-two-model-steps](../history/records/2026-12-15-fixed-pipeline-with-two-model-steps.md)
  (refined), [2026-12-15-model-engines-and-no-shared-service](../history/records/2026-12-15-model-engines-and-no-shared-service.md)
  (superseded), [2026-12-15-read-only-mode](../history/records/2026-12-15-read-only-mode.md) (kept), and the
  five records of 2026-12-22: assistant-does-the-work, models-are-settings, track-and-undo,
  franziska-reads-everything (owner's decisions, with the agent's choices marked inside) and
  one-write-layer (agent's).

## Settled decisions
Owner's decisions are in the history records with the owner's words. Everything below is the agent's
choice (`decided-by: agent` or the "agent chose" part of a record); its risks are open, see the end.
- **Model seam.** `llm.rs` is removed. `crates/digest/src/ai.rs` holds one trait, `Model`, wrapping
  `agent_kit::models::Models::answer` and `run`; tests inject a scripted model. Tasks: `envoy.judge`
  (Judge items, starts at Quick, needs `schema`), `envoy.judge_mail` (Judge mail and messages, Quick,
  `schema`), `envoy.brief` (Write the brief, Deep, `schema`), `envoy.assistant` (Assistant, Standard,
  `tools`). The settings `engine`, `endpoint`, `judge_model`, `brief_model`, the keys `anthropic-key`
  and `model-key`, and the price table go. `judge_limit` stays; a brief stores the tokens the library
  reports and what each step ran on. No migration code: old fields are ignored on read and dropped at
  the next save. Rejected: keeping `llm.rs` beside the library (two ways to reach a model).
- **The pipeline keeps "no tools".** The three pipeline tasks are `answer` calls with a schema. Only
  `envoy.assistant` uses `run`, and its tools call `DigestService` and nothing else: no SQL, no
  `MailService` change, no `Link`, no HTTP of their own.
- **One write layer.** `DigestService` owns every change and its side effects. It gets a `Host` (trait
  in `Config`): `set_read_only(bool)`, `set_autostart(bool)`, `changed(&[Changed])`. The shell's host
  drives `MailService`, `Link`, the autostart plugin and the event `envoy://data-changed`; the command
  line's host drives `MailService` only. Settings are saved by field (`set_settings(patch)`), never as
  a whole object. Rejected: leaving side effects in the shell and repeating them in each caller.
- **Second process.** The running app compares SQLite's `PRAGMA data_version` on its one-minute tick and
  when the window is shown; when another process wrote, it applies read-only and autostart from the
  stored settings again and emits `envoy://data-changed` for everything. Rejected: routing the command
  line through the running app (keys cannot travel that way, and it would need the connection first).
- **Journal.** `agent-kit` history in `history.db` next to `envoy.db`. Targets: `source:<id>` (fields),
  `settings` (fields, without the profile), `profile` (text, merged by line), `item:<id>` (fields:
  mark, important, opportunity status), `view:<name>` (fields). Never keys, never collected items,
  verdicts, briefs, counters or the last-seen time. One instruction, and any operation that touches
  several rows, is one request.
- **Removing a source** marks it removed (`sources.removed_ms`); it and its items disappear from every
  list, run and brief; the tidy after a run deletes both once seven days have passed. Undo inside that
  time clears the mark. Later, and for a mail or WhatsApp source that was switched off (its items are
  deleted at once, as R17 requires), undo restores the source and says the stories will be collected
  again. Rejected: deleting at once and recollecting on undo, which would silently lose saved stories
  and marks.
- **Requests** live in a new crate `envoy-assist` (`crates/assist`) with their own `requests.db`; the
  digest library stays free of the queue and of the connection.
- **Approval guard in code, not in the prompt** (`guard.rs`): R33's cases only. Accounts, keys, the
  WhatsApp link, Gmail changes and sending are not tools or actions at all, so they need no approval.
  Turning read-only off is refused for the Assistant and Franziska (`not_allowed`); turning it on is
  allowed.
- **Source addresses.** The Assistant may add or try a source only at an address that appears in the
  request's `user_words` or in the starter list; otherwise the tool refuses and the Assistant names the
  address in its answer. This is a limit that works without the owner, not an approval.
- **R17 and R24 at the tool.** The Assistant's read tools return mail and chat text only for sources
  that are switched on; for others they return `not_for_model`. Franziska's `read` has no such limit
  (owner's decision).
- **Franziska.** The running tray app serves the nine functions (`agent_kit::connect`), name `envoy`
  (`envoy.dev` in debug builds). A setting `franziska_access` (on by default, not changeable through
  the connection) stops serving when off. `--background` is accepted like `--hidden`, and a second
  start with either flag does not show the window. `action` offers source, mark, importance,
  opportunity status, filter and try-source operations; never mail triage, WhatsApp replies, accounts
  or keys in this milestone.
- **Small new data for the examples** (R31): the view filter (fields plus a free-words condition
  answered by `envoy.judge`, one request per batch, each item asked once per condition); the noise
  share per source (judged stories of the last 28 days with lane none or score under 4, shown from ten
  judged stories on; "noisy" for the Assistant means 0.8 or more); `last_seen_ms` and `away_from_ms`
  (the window being shown after more than twelve hours sets `away_from_ms` to the old `last_seen_ms`).
- **Unjudged brief.** When a scheduled brief cannot be judged or written (at once for `no_model` and
  `not_connected`, otherwise after the existing three attempts), today's brief is saved as the newest
  stories per source, at most 20, headed "Not judged" with the reason. Writing the brief later replaces it.
- **Later, only named here:** "Find sources" (an agent with web search that gets the profile and the
  owner's words, never mail) is M4.

## Design
| Component | Responsibility | Location |
|---|---|---|
| `DigestService` | The one write layer. Every change takes a `ChangeCtx` (request, origin, label), is recorded through `ChangeLog` before it is written, applies its side effects through `Host`, and reports `Changed`. `read_target` and `apply_target` read and write one journal target without recording | `crates/digest/src/service.rs` |
| `host` | `Host` and `Changed`; a no-op host for tests | `crates/digest/src/host.rs` |
| `changes` | `ChangeCtx`, `Origin`, the `ChangeLog` trait (no-op until A2), then `History`: the journal with its `Applier` over `read_target` and `apply_target`, list, undo, restore, erase | `crates/digest/src/changes.rs` |
| `ai` | The model seam: `Model` trait, task ids and `TaskSpec`s, the production adapter over `Models`, source text wrapped with `quote_untrusted` | `crates/digest/src/ai.rs` |
| `judge`, `brief` | Unchanged prompts, schemas and checks; they call `ai::Model` with a task id instead of `llm::Client` with a model name | `crates/digest/src/{judge,brief}.rs` |
| `views` | View filter, noise share, what arrived since a time | `crates/digest/src/views.rs` |
| `envoy-assist::requests` | Saved queue, one at a time; states, questions, approvals, follow-ups, resume; a `Worker` trait the Assistant fills | `crates/assist/src/requests/` |
| `envoy-assist::assistant` | Prompt, tool list over `DigestService` (`tools.rs`), the guard (`guard.rs`), one `run` per request | `crates/assist/src/{assistant,tools,guard}.rs` |
| `envoy-assist::link` | The nine functions over `DigestService`, `MailService` (read only), the chat `Store` and the queue; registration | `crates/assist/src/link.rs` |
| Shell | Thin commands (`assist_commands.rs`, one command forwarding to `Models::ui`), the `Host`, the serve handle, `--background`, `envoy://data-changed`, `envoy://requests`, `envoy://open` | `src-tauri/src/` |
| UI | Instruction box, requests, record of changes (`src/app/assist/`), Models page (`src/app/digest/Models.tsx` mounting `src/agent-kit/models`), filter line, noise figure | `src/` |

Dependency direction: `front end -> shell -> envoy-assist -> envoy-digest -> {envoy-mail,
envoy-whatsapp, agent-kit}`; `envoy-cli -> envoy-digest`; `envoy-assist -> agent-kit` (tools, connect).
No library depends on Tauri. Inside `envoy-digest`, `judge` and `brief` depend on `ai` and `model` only,
and nothing depends on `service`. `agent-kit` is copied to `crates/agent-kit` (web part to
`src/agent-kit/models`) and listed under `[workspace] exclude`, so `--workspace` checks cover Envoy's
own code; it still resolves in the workspace's `Cargo.lock` (confirm at C1).

Interfaces frozen before the wave that needs them (the coordinator changes them, never a worker):
- After A0: `ChangeCtx`, `ChangeLog`, `Host`, `Changed`, `read_target`, `apply_target`, the target names
  above, `set_settings(patch, ctx)`.
- After C1: `ai::Model` (`answer(task, AnswerRequest) -> Answer`, `run(task, RunRequest) -> RunOutcome`)
  and the four task ids.
- Before wave 2: `DigestService::{set_view, view, source_noise, arrived_since, seen}` signatures and
  `envoy_assist::Assist::open(AssistConfig) -> Assist` with `submit`, `progress`, `answer`, `cancel`,
  `list` and the `Worker` trait.

Files by state: `envoy.db` (migration 3: `sources.removed_ms`; filters, `last_seen_ms` and
`away_from_ms` are rows of `settings`), `history.db`, `requests.db`, all in the data folder; presets and
task choices in the shared folder (`%APPDATA%\Agentic`, the dev profile's own folder in debug builds, as
Engram does); provider keys in Credential Manager under `agentic-models`.

A run and a request: a request that starts a workflow takes the existing run lock (`envoy.lock`); the
schedule tick keeps skipping while it is held. `read`, `settings`, `history` and `action` answer while
a request works.

## Tasks
`needs` lists tasks that must be merged first. `owns` paths are disjoint inside a wave.
- [x] A0 One write layer and events - needs: -; owns: `crates/digest/src/{service.rs,model.rs,store.rs,host.rs,changes.rs,lib.rs}`, `crates/digest/tests/write.rs`, `crates/cli/src/main.rs`, `src-tauri/src/{lib.rs,digest_commands.rs,commands.rs,whatsapp_commands.rs}`, `src/core/{api.ts,types.ts,digest-types.ts,digest.ts,sample-digest.ts}`, `src/app/App.tsx`, `src/app/digest/Settings.tsx`; done when: AC31; `Host` carries read-only and autostart from every caller; every write takes a `ChangeCtx` into a no-op `ChangeLog`; `read_target` and `apply_target` exist for the five target kinds; migration 3 and removal by mark with the seven-day tidy; settings saved by field from the window; `franziska_access` exists (no effect yet); `--background` starts hidden and a second hidden start does not show the window; views reload on `envoy://data-changed`; behaviour otherwise unchanged; verify: `cargo test -p envoy-digest --test write`, `pnpm verify`
- [x] C1 Library in (coordinator) - needs: A0; owns: `Cargo.toml`, `Cargo.lock`, `crates/agent-kit/**`, `src/agent-kit/**`, `crates/assist/Cargo.toml`, `crates/digest/Cargo.toml`, `src-tauri/Cargo.toml`, `crates/digest/src/ai.rs` (trait and task ids only), `package.json`, `pnpm-lock.yaml`; done when: the library is copied with `update-library` (parts `rust=crates/agent-kit`, `web=src/agent-kit/models`), `rusqlite` still resolves to one 0.43, an empty `envoy-assist` crate is a workspace member, `ai::Model` is declared; verify: `pnpm verify`, `cargo tree -d` shows one `libsqlite3-sys`
- [x] A1 [P] Models - needs: C1; owns: `crates/digest/src/{ai.rs,judge.rs,brief.rs,llm.rs,service.rs,model.rs,schedule.rs,error.rs}`, `crates/digest/tests/{models,judge,brief,mail,messages,collect,library}.rs`, `crates/digest/tests/support/**`, `crates/cli/src/main.rs`, `src-tauri/src/{lib.rs,digest_commands.rs}`, `src/core/{api.ts,types.ts,digest-types.ts,sample-digest.ts}`, `src/app/App.tsx`, `src/app/digest/{Settings.tsx,Models.tsx,Today.tsx}`, `src/design/**`; done when: AC29, AC30, AC16 and AC21 pass; `llm.rs`, the engine settings, the two model keys and the price table are gone; the Models page is mounted with the `--ak-*` variables mapped; the brief shows tokens and what it ran on; the unjudged brief; verify: the AC29 and AC30 commands, `pnpm verify`, `cargo check -p envoy`
- [x] A2 [P] History - needs: A0, C1; owns: `crates/digest/src/changes.rs`, `crates/digest/tests/history.rs`; done when: AC32 (its test builds the service itself, without `tests/support`); the coordinator wires `History` into the shell and the command line at the merge; verify: `cargo test -p envoy-digest --test history`, `pnpm verify`
- [x] A3 [P] Data for the examples - needs: A1, A2; owns: `crates/digest/src/{views.rs,service.rs,model.rs,store.rs}`, `crates/digest/tests/views.rs`, `src-tauri/src/{lib.rs,digest_commands.rs}`, `src/core/{api.ts,types.ts,digest-types.ts,digest.ts,sample-digest.ts}`, `src/app/App.tsx`, `src/app/digest/{Opportunities.tsx,Library.tsx,Inbox.tsx,Sources.tsx}`, `src/design/**`; done when: AC33; the filter line with Clear in the three views; the noise figure in Sources; last seen kept when the window is shown; verify: `cargo test -p envoy-digest --test views`, `pnpm verify`, the views on sample data at both sizes
- [x] A4 [P] Requests queue - needs: A1, A2; owns: `crates/assist/src/{lib.rs,requests/**}`, `crates/assist/tests/requests.rs`; done when: AC35 with a scripted `Worker`; verify: `cargo test -p envoy-assist --test requests`, `cargo clippy -p envoy-assist --all-targets -- -D warnings`
- [x] A5 [P] Assistant - needs: A3, A4; owns: `crates/assist/src/{assistant.rs,tools.rs,guard.rs}`, `crates/assist/tests/assistant.rs`; done when: AC34; verify: `cargo test -p envoy-assist --test assistant`, clippy as A4
- [x] A6 [P] Instruction box, requests and history in the window - needs: A3, A4; owns: `src-tauri/src/{assist_commands.rs,lib.rs}`, `src/core/{api.ts,types.ts,assist-types.ts,assist.ts,sample-assist.ts}`, `src/app/assist/**`, `src/app/App.tsx`, `src/design/**`; done when: AC37 for the instruction box, requests (question, approval, stopped, continue), and the record of changes (undo one, undo a request, restore the profile, erase); verify: `pnpm verify`, `cargo check -p envoy`, browser on sample data at both sizes
- [x] A7 Connection for Franziska - needs: A5, A6; owns: `crates/assist/src/link.rs`, `crates/assist/tests/connect.rs`, `src-tauri/src/lib.rs`, `src/app/App.tsx`, `src/app/digest/Settings.tsx`, `src/core/{api.ts,types.ts}`; done when: AC36; the handle is kept while serving and `stop()` runs on exit; `open` brings the window to an item, a setting, the history or a request; the access switch in Settings; verify: `cargo test -p envoy-assist --test connect`, `pnpm verify`
- [ ] A8 Live walk, release build, documents (coordinator) - needs: A7; owns: `docs/**`, `.claude/rules/mail-code.md`, `AGENTS.md`, `README.md`; done when: AC37 complete, AC38 observed, AC39 with Franziska or recorded as open; `pnpm app:build` and the `.lnk` refreshed; ARCHITECTURE, security, HANDOFF, the mail-code rule ("no tools" now names the pipeline, and the Assistant's limits) and README "First brief" brought up to date; verify: runtime walks, `pnpm verify`, `pnpm app:build`

## Parallelism and ownership
| Wave | Tasks | Note |
|---|---|---|
| 0 | A0 alone, then C1 by the coordinator | Everything later builds on the write layer and the seams |
| 1 | A1 with A2 | A1 holds every hotspot; A2 writes two files and no UI |
| 2 | A3 with A4 | A3 holds the digest hotspots; A4 stays inside `crates/assist` |
| 3 | A5 with A6 | Both work against the interfaces frozen before wave 2 |
| 4 | A7 alone | Touches the shell and settings again |
| 5 | A8 by the coordinator | Live checks and documents |

Hotspots have one owner per wave: `crates/digest/src/{service.rs,model.rs,store.rs}` and migration 3
(A0, then A1, then A3), `src-tauri/src/{lib.rs,digest_commands.rs}` (A0, A1, A3, then A6 and A7 for
`lib.rs`), `src/core/{api.ts,digest-types.ts,sample-digest.ts}` and `src/app/App.tsx` (A0, A1, A3, A6,
A7), `Settings.tsx` (A0, A1, A7). `Cargo.toml`, lockfiles, `package.json`, `crates/assist/src/lib.rs`
after A4 and `docs/**` belong to the coordinator; a worker reports what it needs there. Verify runs
after every merge. Dispatches are recorded at the end of this file.

## Verification
- AC29-AC36, AC16 and AC21: the named `cargo test` commands with a scripted model, temporary folders
  and injected secrets. No test reads the real shared folder, a real key or a real model.
- AC37: browser on sample data at 900 x 600 and 1440 x 900, with a keyboard pass.
- AC38 and AC39: runtime walks. Live requests use the Claude provider through the signed-in
  subscription with the smallest model in all three presets, the development data folder with sample
  or public sources, and a handful of calls. No mail or chat of the owner is sent in a live check.
  [HANDOFF.md](../HANDOFF.md) still says to ask before a real model request; the coordinator settles
  that with the owner's words before A8 or records AC38 as open.
- OpenRouter and Ollama are covered by the library's own tests against stand-in servers only.
- `cargo check -p envoy` after every Rust task: the `Send` errors of service futures show only there.
- ARCHITECTURE.md, security.md and HANDOFF.md are not edited before A8; until then the Design section
  above is the current design, and the coordinator is the only one who edits them.

## Open questions and risks
None of these risks is accepted by the owner.
- Open risk (told in general terms through the backbone plan, 2026-12-22): the Assistant reads mail and
  chat text of sources that are switched on and can change sources, interests, marks, filters and
  settings; text written for it can cause a wrong change without a question. It shows in the record
  and can be undone. It cannot send, reach an account or key, or switch read-only off.
- Open risk, not yet told to the owner: the Assistant can add a source, and a collector then requests
  that address. The address must appear in the owner's words or the starter list, which blocks an
  address invented from mail text, but not one the owner pasted from an untrusted place.
- Open risk, not yet told to the owner: with Franziska's access on, mail and chats of every connected
  account, including accounts never switched on for Envoy's models, are readable through the connection
  and go wherever her model runs. Any program running as this Windows user can read the connection
  token from the registration file.
- Open risk, not yet told to the owner: the cost bound in money (old N5, US$0.25 a day) is gone with
  the price table; Envoy now bounds counts and reports tokens only.
- Open risk: undo does not reach Gmail or WhatsApp, and a mail or WhatsApp source switched off loses
  its collected items for good (they are collected again only as far as the three-day window reaches).
- Open risk: two processes (window and command line) write `history.db`; the library's journal has
  been used from one process only. A0's test covers the settings path; A2 adds a two-process case or
  the command line is made to refuse changes while the window runs.
- Open risk: the Claude provider starts one `claude` process per request; judging 300 stories is about
  15 starts plus mail batches. Time per run has been measured once (2.7 s for one request).
- Open question: should Franziska's `action` later offer mail triage (read, star, archive, bin) while
  read-only mode is off? Left out here.
- Open question: where `Deep` is empty or equal to `Standard`, the brief task simply uses it; should
  Envoy say so on the Today view?
- Paused by this milestone: M2's open items (PLAN.md).

## Dispatches
Waves 0 to 4 are merged (see `git log`; dispatch bases were not recorded here). A8 was run by a worker
from base `3ded2cc`.

State of A8 on 2026-12-22: `pnpm verify` and `pnpm app:build` passed; AC37 seen on sample data; AC38 seen
except choosing a model on the Models page (the presets already had one); AC39 not possible, because
Franziska knows only Engram (`src-tauri/src/ext/apps.rs` in her repository). Left: build the release in the
main checkout after the merge.
