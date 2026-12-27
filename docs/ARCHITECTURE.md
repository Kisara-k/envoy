# Architecture

How the system is, or is planned to be, built. States the current outcome only: reasoning and rejected
alternatives belong in [history/](history/README.md), required behavior in [SPEC.md](SPEC.md), upcoming
work in [PLAN.md](PLAN.md).

Status: implemented <!-- proposed | implemented | partly implemented; PLAN.md says which parts -->
The libraries, the command line and the window are implemented and checked against stand-ins for Google,
the sources and the model. What has not yet met a real service is listed in PLAN.md and HANDOFF.md.

## Context and scope
Inside: a Windows desktop window, the mail, WhatsApp, digest and Assistant libraries and a command-line
program. Outside: Google (OAuth and the Gmail REST API), the sources being read (feeds, Hacker News'
search API, Reddit's API, the X API, Devpost, watched pages), the model providers the owner's presets name
(Claude through the Claude Code program, OpenRouter, Ollama), the owner's default browser, Windows
Credential Manager, the folder the owner's applications share (`%APPDATA%\Agentic`; debug builds use
`%APPDATA%\Agentic.dev`) and a connected agent, another application on this computer.

## Overview
A Cargo workspace. `envoy-mail` owns everything about Gmail. `envoy-whatsapp` owns the owner's WhatsApp
account as a linked device: the connection and the text of messages received. `envoy-digest` owns sources,
collected items, judging, briefs, the schedule decision and every change to them; it reads mail through
`envoy-mail` and chats from `envoy-whatsapp`'s store as two more sources. `envoy-assist` owns the requests
to Envoy's Assistant, the Assistant itself and the connection for agents. `agent-kit` is a copy of the
owner's shared library (model presets, journal, connection); Envoy does not edit it. `envoy` (`src-tauri`)
is a thin Tauri 2 shell that exposes the libraries as commands to a React 19 front end and runs the schedule
while it sits in the notification area. `envoy-cli` runs digest operations without a window.

A run is a fixed pipeline, and only two of its steps use a language model:

```text
collect (per source, no model) -> merge same stories -> judge (batches)
   -> shortlist per lane (code) -> read shortlisted pages (code) -> compose brief (one call)
   -> enforce limits and links (code) -> save brief
```

In the pipeline, and for the free-words condition of a view filter, the model has no tools. It receives text
and returns JSON that names stories by number; code decides what is fetched, stored, shown and linked. The
Assistant is the one task that has tools (see "The Assistant" below).

## Components
| Component | Responsibility (what it owns, and what it does not) | Location |
|---|---|---|
| `envoy-mail::service` | `MailService`: accounts, list, open, actions, labels. No digest knowledge | `crates/mail/src/service.rs` |
| `envoy-mail` others | `auth` (OAuth), `gmail` (REST), `mime`, `sanitize`, `store` (mail cache), `vault` (`SecretStore`), `model`, `error`, `paths` | `crates/mail/src/` |
| `envoy-whatsapp::store` | `Store` over `whatsapp.db`: message text by chat, which chats have news, whether a session exists. Talks to nothing | `crates/whatsapp/src/store.rs` |
| `envoy-whatsapp::link` | `Link` (cargo feature `link`): pairing by code, receiving, sending a text the owner typed, unlinking. The only module that knows the `whatsapp-rust` client | `crates/whatsapp/src/link.rs` |
| `envoy-digest::service` | `DigestService`, the one write layer and programmatic interface for everything that is not mail: sources, runs, items, feedback, opportunities, filters, briefs, settings, keys. Orchestrates the pipeline; no HTTP, SQL or prompt text | `crates/digest/src/service.rs` |
| `host`, `changes`, `history` | `Host` and `Changed` (side effects of a change), `ChangeCtx` and the `ChangeLog` seam, and `History`: the journal in `history.db` with list, undo, restore and erase | `crates/digest/src/{host,changes,history}.rs` |
| `views` | View filter, noise share and "what arrived" rules, and the prompt for a filter's free-words condition | `crates/digest/src/views.rs` |
| `sources` | One collector per source kind behind `collect(source) -> Vec<Found>`: `feed` (RSS/Atom), `hn`, `reddit`, `x`, `devpost`, `page`, `mail`, `whatsapp`. The only modules that know a source's wire format | `crates/digest/src/sources/` |
| `text` | HTML to text, link canonicalizing, title similarity, safe page fetch (size, time and host limits) | `crates/digest/src/text.rs` |
| `store` | SQLite `envoy.db`: sources, items, briefs, settings | `crates/digest/src/store.rs` |
| `ai` | The one seam to models: the `Model` trait, the four task ids and specs, the adapter over `agent-kit` models, and stored text marked as content. Tests script it | `crates/digest/src/ai.rs` |
| `judge` | Prompt, schema and batching for judging stories; turns replies into verdicts | `crates/digest/src/judge.rs` |
| `brief` | Shortlisting, page reading for the shortlist, the compose prompt and schema, enforcing limits, Markdown | `crates/digest/src/brief.rs` |
| `schedule` | Pure decision: what is due given the schedule, the clock and the last runs | `crates/digest/src/schedule.rs` |
| `catalog` | The starter list of sources | `crates/digest/src/catalog.rs` |
| `envoy-assist::requests` | The saved queue: states, questions, approvals, follow-ups, resume; `Worker` is its seam | `crates/assist/src/requests/` |
| `envoy-assist::{assistant,tools,guard}` | The Assistant: prompt, one model run per request, tools over `DigestService` and `History`, and the rules decided in code | `crates/assist/src/` |
| `envoy-assist::link` | The nine functions served to a connected agent, and their registration | `crates/assist/src/link.rs` |
| Shell | Tauri commands mapping onto the libraries; the schedule tick, tray icon, notification, autostart, the `Host`, the connection's handle, opening URLs. No mail or digest logic | `src-tauri/src/` |
| `theme` (shell) | Opens the appearance settings, gives a new window its colors before the first paint, sets the window's zoom, serves the `theme` command and reports changes with the event `theme-version` | `src-tauri/src/theme.rs` |
| `theme-kit` | Copy of the shared library, never edited: settings, presets and stylesheet in Rust; tokens, controls, the Appearance settings, tooltips and toasts for the front end. Envoy's own defaults are in `theme-kit.json` | `crates/theme-kit/`, `src/theme-kit/` |
| Command line | `status`, `run`, `brief`, `show`, `sources`, `starters`, `profile`, `key` on the same libraries; the owner's real data unless `--dev` or `ENVOY_HOME` says otherwise | `crates/cli/src/main.rs` |
| Front end | Views and interaction state. Talks to the shell only through `src/core/api.ts` | `src/` |
| Styles | `index.css` sets the layer order (`reset, ui-kit, app, theme, user`); `tokens.css` holds Envoy's own values (`--app-...`) for dark and light; the shared controls and the shared Models page keep the look of their libraries | `src/design/` |
| Stand-ins | Fake Google (`crates/mail/tests/support/`), fake sources and a scripted model (`crates/digest/tests/support/`) | tests |

## Dependencies
- `front end -> shell -> envoy-assist -> envoy-digest -> {envoy-mail, envoy-whatsapp, agent-kit}`;
  `shell -> theme-kit`;
  `envoy-cli -> {envoy-digest, envoy-mail, envoy-whatsapp}`; `envoy-assist -> {envoy-mail,
  envoy-whatsapp}` (reading only, for the connection) and `agent-kit` (tools, connection). No library
  depends on Tauri.
- Only the shell enables `envoy-whatsapp`'s `link` feature. The other libraries and the command line see
  the store alone, so a collection never needs a connection and two processes never share a session.
- Inside `envoy-digest`: `judge`, `brief` and `views` depend on `ai` and `model` only; nothing depends on
  `service`.
- Each outside service is touched in one place: Google in `envoy-mail::{auth, gmail}`, models in
  `agent-kit` behind `ai`, each source in its collector, WhatsApp in `envoy-whatsapp::link`, Credential
  Manager in `vault` (and in `agent-kit` for provider keys), SQLite in the `store` modules and the journal.

## Interfaces
| Interface | Provider | Consumers | Contract (where defined) | Stability |
|---|---|---|---|---|
| `MailService` | `envoy-mail` | Shell, `envoy-digest::sources::mail`, command line | `crates/mail/src/service.rs`, `model.rs` | draft |
| `DigestService` | `envoy-digest` | Shell, command line, `envoy-assist` | `crates/digest/src/service.rs`, `model.rs` | draft |
| `envoy_whatsapp::Store`, `Link` | `envoy-whatsapp` | `Store`: `envoy-digest::sources::whatsapp`, shell, command line. `Link`: shell only | `crates/whatsapp/src/store.rs`, `link.rs`, `model.rs` | draft |
| `ai::Model` | `envoy-digest` | pipeline, filters, Assistant, tests | `crates/digest/src/ai.rs` | draft |
| `Host` | the shell and the command line | `DigestService` | `crates/digest/src/host.rs` | draft |
| `Assist`, `Worker` | `envoy-assist` | Shell, connection | `crates/assist/src/requests/` | draft |
| Connection (nine functions) | `envoy-assist::link` | A connected agent | `agent-kit` `docs/INTERFACES.md`; `crates/assist/src/link.rs` | draft |
| Tauri commands | Shell | Front end | `src-tauri/src/{commands,digest_commands,whatsapp_commands,assist_commands,theme}.rs`, mirrored by hand in `src/core/api.ts` and `types.ts` (change both together) | draft |
| `SecretStore` | `envoy-mail::vault` | both libraries, tests | Trait in `crates/mail/src/vault.rs` | draft |
| `Endpoints` | each library's `model` | collectors, `auth`, `gmail`, tests | Base URLs of every outside service; defaults are the real ones, tests point them at stand-ins | stable |

`MailService` operations are unchanged: `oauth_client_ready`, `set_oauth_client`, `sign_in`,
`cancel_sign_in`, `list_accounts`, `remove_account`, `mailbox`, `list_threads`, `get_thread`,
`modify_thread`.

`DigestService` operations: `overview`, briefs, `run(what)` with `status`, `run_if_due`, `run_messages`,
items and feedback (`list_items`, `mark_item`, `set_opportunity_status`, `set_important`), sources
(`list_sources`, `save_source`, `delete_source`, `try_source`, `starter_sources`), `settings` and
`set_settings(patch, ctx)` (by field, never the whole object), keys, `set_view`/`view`, `source_noise`,
`arrived_since`, `seen`, and `read_target`/`apply_target` for the journal. Every change takes a `ChangeCtx`
(request, who, label), is recorded before it is written, applies its side effects through `Host` and
reports `Changed`. Results are plain serializable data and every future is `Send`.

`Link` operations: `status` (state, the code to scan as rows of cells, counts), `connect`, `disconnect`,
`unlink`, `send_text(chat, text)`. `Store`: `linked`, `record`, `chats`, `chat`, `messages`, `news(since,
groups)`, `tidy`, `clear`.

## Data and state
- Data folder: `%LOCALAPPDATA%\Envoy` (debug builds: `Envoy Dev`); `ENVOY_HOME` overrides it and tests set
  it. SQLite files: `mail.db` (mail cache), `envoy.db`, `history.db` (the record of changes), `requests.db`
  (requests to the Assistant), and for WhatsApp `whatsapp.db` (message text) and `whatsapp-session.db` (the
  linked device's keys, written by the client library).
- Appearance: `%APPDATA%\envoy\appearance.toml` (debug builds: `envoy-dev`), or in the `ENVOY_HOME` folder when
  that is set. Appearance presets are shared by the owner's applications; `AGENTIC_PRESETS_DIR` moves them.
- Model presets and the preset of each task are in the shared folder; provider keys in Credential Manager
  under `agentic-models`.
- `envoy.db` tables:
  - `sources(id, kind, name, config json, lane_hint, enabled, every_min, last_run_ms, last_ok_ms, last_error,
    state json)`. `state` is the collector's own memory: a watched page's line hashes, the newest X post
    seen, the mail conversations already read.
  - `items(id, source_id, external_id, url, canon_url, title, author, text, published_ms, found_ms, hash,
    same_as, extra json, judged_ms, lane, score, summary, why, tags json, opp json, mark, opp_status,
    brief_id, important, notified)` with `UNIQUE(source_id, external_id)`. `same_as` points at the story this item is further
    coverage of. `text` is at most 4,000 characters of plain text. `mark` is one of none, saved,
    dismissed, more, less. `important` is the owner's own mark on a message (null: the verdict decides)
    and `notified` says a message was already reported as important.
  - `briefs(id, day, created_ms, headline, body json, usage json)` with `UNIQUE(day)`; `day` is the local date.
  - `answers(item_id, condition, fits)`: a model's yes or no on a story for a filter's free-words condition
    (migration 4).
  - `sources.removed_ms` marks a removed source (migration 3).
  - `settings(key, value json)`: the owner's settings, view filters, `last_seen_ms` and `away_from_ms`, the day's counters (stories judged, X posts read),
    failed attempts at today's brief, model usage not yet attributed to a brief, the last run report.
  - The schema version is SQLite's `user_version`.
- `whatsapp.db` tables: `chats(jid, name, is_group, last_ms)`, `messages(chat, id, sender_name, ts_ms,
  text, from_me)` with at most 2,000 characters a message, kept 30 days, and `meta` (whether a session
  exists). Media is stored as a word such as `[image]` plus its caption.
- One run at a time: a run holds an operating-system lock on `envoy.lock` in the data folder, so the window
  and the command line never run at once and a crashed run leaves nothing to clean up.
- Nothing in `envoy.db` is a credential. Items from mail hold mail text (see [security.md](security.md));
  `forget_account` deletes them with `secure_delete` on.
- Secrets in Credential Manager under service `envoy` (`envoy-dev` in debug builds): the OAuth client, one
  refresh token per account, `x-bearer`, `reddit-client` (id and secret).
- Same-story merging happens when an item is stored: same `canon_url` (scheme, `www.`, tracking
  parameters and fragment removed), else a title of at least four words whose word set is at least 0.7
  alike (shared words over all words) to a story found in the last three days. Mail and watched pages are
  never merged.
- Mail as a source: every connected account has a source that is off until the owner switches it on.
  For those switched on, the inbox conversations of the last three days (a Gmail query kept with the
  source) are listed through `MailService` (so the mail cache and quota rules apply), a
  conversation is opened only when its history id is new, and its newest messages become the item text.
  The item's link is the conversation in Gmail, never a link from the message. Switching the source off
  deletes its items; mail text is cleared after seven days.
- WhatsApp as a source: one source exists while a session exists, off until the owner switches it on.
  The link stores each arriving message; nothing is downloaded from before linking. A collection reads
  from the store the chats in which someone else wrote since the last collection and the owner has not
  written last (direct chats only unless groups are switched on), and makes one item per chat from its
  latest twelve messages. The item has no link. An arriving message wakes the schedule: half a minute
  later the chats alone are collected and judged (`run_messages`).
- One row per conversation: a mail or chat item carries `extra.thread`; storing a newer state of the same
  conversation removes the earlier row (unless the owner kept it or a brief used it) and carries the
  owner's importance mark over.
- Importance: a message item counts as important when the owner marked it so, or, without a mark, when
  its verdict is a lane other than none with a score of at least 7. The owner's marks are given to the
  model with later judging requests as examples. Items that become important are reported once in the
  run report (`important`: who, never what), which the shell turns into a notification.
- Judging: stories without `judged_ms` and without `same_as`, taking turns between sources, up to the
  day's limit, in batches of 20, three batches at a time, mail and chats in requests of their own. A batch the model
  declines or answers unusably is split in half until the story that causes it stands alone and is set
  aside; a failure of the service stops judging and leaves the rest waiting. Each story is sent as its number, source name, title, date,
  signals (points, comments, further coverage) and up to 700 characters of text (1,500 for mail).
- Unjudged brief: a scheduled brief that cannot be judged or written (at once without a model, otherwise
  after three attempts) is saved as the newest stories per source, at most 20, headed "Not judged" with the
  reason; writing the brief later replaces it.
- Composing: per lane the best unjudged-out stories (score at least 6, not dismissed, not in a brief,
  found in the last three days; at most 12 knowledge, 8 opportunity, 8 mail). The pages of the knowledge
  and opportunity shortlist are fetched (at most 2,500 characters each kept). One request returns the
  headline and the chosen entries by story number. Code then drops unknown numbers, cuts to 5, 3 and 5,
  attaches links from the items, removes web and mail addresses from the model's words, accepts an
  opportunity's deadline as read on its page only when the words the model quotes for it are found in the
  fetched page, stores the brief and stamps the items with its id. Pages are never fetched for items that
  came from mail or a chat. When every source failed, or the model cannot be reached, no brief is written.
- Front end state: one small store per area (`src/core/store.ts` for mail, `src/core/digest.ts` for
  everything else, `src/core/assist.ts` for requests).
- Events from the shell: `envoy://run` (a run starts, progresses or ends), `envoy://whatsapp` (link state
  or a stored message), `envoy://data-changed` (a list of `Changed`; views load again), `envoy://requests`
  (the id of a changed request) and `envoy://open` (the connection asks the window to show something; a
  page still loading takes it with `take_open`).
- Other processes: once a minute and when the window is shown, the shell compares SQLite's
  `data_version`; after a write by the command line it applies read-only and autostart again and reports
  everything as changed.

## History
`History` records, in `history.db`, every change the owner, the Assistant or a connected agent makes, before it is
written, with before and after. Targets: `source:<id>` (fields), `settings` (fields, without the profile),
`profile` (text, merged by line), `item:<id>` (mark, importance, opportunity status) and `view:<name>`.
Keys, collected items, verdicts, briefs, counters and the last-seen time are never recorded. One request
groups the changes of one instruction or of one operation over several rows. Undo works on one change,
several or a request, keeps later changes and asks only when both touched the same field or passage. A
removed source is only marked; the tidy after a run deletes it and its items after seven days. How far undo
goes is decided in one function, `reach` in `history.rs`: undo refuses by it, and each `ChangeEntry` carries
its answer (`undoable`, `undoNote`) to the window, the Assistant and a connected agent.

## The Assistant
- Queue: one request is worked on at a time. States: waiting, working, needs_answer, needs_approval, done,
  stopped. A request waiting for the owner does not hold up the next; one working when Envoy closed is
  stopped and can be continued. A resumed or answered request is not given a second execution of a call it
  already made; a follow-up may repeat one.
- Run: one `ai::Model::run` of the task `envoy.assistant` per stretch of work, at most 40 steps and ten
  minutes. A request taken up again is told the calls made, without the stored text it had read.
- Tools: read sources, settings, items, briefs, what arrived, filters and recent changes; add, try, change,
  switch and remove sources; set settings, marks, importance, status and filters; run collect or brief;
  undo and erase; ask the user; finish. They call `DigestService` and `History` only: there is no tool for
  accounts, keys, the WhatsApp link, Gmail or sending.
- Guard, in code (`guard.rs`): approval for erasing a recorded change, removing more than three sources in
  a request, and switching off a mail or WhatsApp source, unless the owner's own words asked for exactly
  that; read-only can be switched on but not off; a source is added or tried only at an address found in
  the owner's words or the starter list; mail and chat text reaches the model only from sources switched
  on; the profile is not rewritten in a request that read messages unless the owner spoke of interests.

## Connection for agents
While the setting `agentAccess` is on, the running app serves the nine functions of `agent-kit`'s
connection on 127.0.0.1 and writes a registration file, with port and token, to `apps/envoy.json`
(`envoy.dev.json` for debug builds) in the shared folder. Switching the setting off stops serving and
removes the file. `read` covers everything the owner reads in Envoy, mail and chats of every account
included; what needs a model is handed to the queue with `request`; `action` writes through `DigestService`
into the journal, and a destructive one returns `needs_approval` and waits in Envoy's window. The agent starts a
closed Envoy with `--background`, which creates no window; a second start with that flag or `--hidden` leaves
the running one as it is.

## Models
Four tasks are registered with `agent-kit`: Judge items and Judge mail and messages (start at Quick), Write
the brief (Deep) and Assistant (Standard, needs tools). Presets, providers and keys are the library's; the
Models page mounts its interface. A task with no model says so; nothing else switches by itself.



## Cross-cutting concerns
- Errors: each library has one `Error` enum serialized as `{kind, message}`; digest kinds the UI acts
  on: `needs_key`, `needs_setup`, `offline`, `rate_limited`, `busy`, `refused`, `not_found`, `other`.
- Untrusted text: everything collected, and everything the model returns, is shown as plain text. The
  model's reply can select and describe stories, never add a link, a source or an action.
- Security and data flows: see [security.md](security.md).
- Logging: none of item text, mail content, keys or tokens; run reports carry counts, per-source errors
  and token usage only.
- Spending: the number of stories judged a day is limited and each brief stores the tokens the library
  reports; Envoy estimates no money amount.
- Schedule: the shell asks `run_if_due` once a minute. Collection is due when the interval since the
  last one has passed; the brief is due when today has none and the local time is past the set time,
  which also covers a missed morning. A brief that fails is tried again after 15 minutes, then after an
  hour, and after three failures waits for the owner.

## Quality strategy
- N1, R22: `SecretStore` boundary plus tests that scan both database files for keys and tokens.
- N2: mail summaries cached by history id; test counts requests on the stand-in server.
- N5, R21: limits enforced in `service`; tests count stories sent; tokens stored per brief.
- N6: a run saves after each step; tests run without a model and with a failing source.
- Levels: unit tests in `text`, `schedule`, `mime`, `sanitize`; integration tests of both services
  against stand-in HTTP servers (real `reqwest`, real SQLite in a temp folder, in-memory secrets, a
  scripted model); front-end store tests with vitest. No test calls a real service.
  `pnpm verify` runs type-check, lint, format check, vitest, `cargo fmt --check`, clippy and `cargo test`.
- UI checks run the front end in a browser on sample data: `src/core/api.ts` uses a sample backend when it
  is not inside Tauri (dev builds only). There the appearance is the first look, light or dark as the browser
  asks (`src/core/sample-theme.css`, checked by a test); choosing another shows only in the real window.

## Runtime and deployment
`pnpm app:build` produces `target/release/envoy.exe` (no installer) and `cargo build --release -p envoy-cli`
produces `envoy-cli.exe`. A git-ignored `Envoy.lnk` in the repository root points at the window. One
window instance at a time; with autostart on, Windows starts it hidden at sign-in.

Window lifecycle (`src-tauri/src/lifecycle.rs`): closing the window destroys it and its WebView while the
process, tray, schedule, WhatsApp link and the connection for agents go on, unless `keepInTray` is off, when
Envoy ends. A hidden start creates no window. The tray, a second start or a connected agent's `open` creates it from
its entry in `tauri.conf.json` (`create: false`). Runs and requests belong to the process and go on; the new
page reads their state and opens on the page last shown (`src/core/page.ts`). While the page holds unsaved
text, an undecided undo or a waiting sign-in (`src/core/unsaved.ts`), closing only hides the window.
`envoy.exe --quit` ends a running Envoy as Quit in the tray does, and does nothing without one.

## Significant design decisions
Current outcome only; reasoning, alternatives and superseded decisions are in the linked records.
| Id | Decision | Status | History record |
|---|---|---|---|
| D1 | Gmail REST API with desktop OAuth (loopback redirect, PKCE), scope `gmail.modify`, owner's own Cloud project published unverified; not IMAP or app passwords | accepted | 2026-12-10-gmail-rest-api-with-desktop-oauth |
| D2 | Tauri 2 + React shell over window-independent Rust libraries, so a command line and an MCP server can reuse them | accepted | 2026-12-10-tauri-shell-over-core-crate |
| D3 | No local mail replica: fetch on demand, cache by history id | accepted | 2026-12-10-cache-by-history-id |
| D4 | The mail client becomes the digest app Envoy; mail is one source; writing mail is dropped | accepted | 2026-12-15-mail-client-becomes-digest-app |
| D5 | The brief is a fixed pipeline with two model steps and no tools, instead of an agent that browses; collected items are kept in an own store | accepted | 2026-12-15-fixed-pipeline-with-two-model-steps |
| D10 | An Assistant with tools over `DigestService` carries out instructions; approvals are few and decided in code | accepted | 2026-12-22-assistant-does-the-work |
| D11 | `DigestService` owns every change and its side effects | accepted | 2026-12-22-one-write-layer |
| D12 | Changes are recorded and can be undone | accepted | 2026-12-22-track-and-undo |
| D13 | A connected agent reads and uses Envoy through functions served on this computer | accepted | 2026-12-22-franziska-reads-everything |
| D8 | Models are the owner's presets through the shared library (Claude through the owner's Claude Code program, OpenRouter, Ollama); no model or price is built in | accepted | 2026-12-22-models-are-settings |
| D7 | WhatsApp through an unofficial linked-device client (`whatsapp-rust`), read-mostly: no presence, no receipts, no history, sending only what the owner typed; chats reach the model only when switched on | accepted | 2026-12-15-whatsapp-as-a-linked-device |
| D6 | Reddit and X only through their official APIs with the owner's keys; everything else through feeds and public JSON | accepted | 2026-12-15-social-sources-through-official-apis |
| D14 | Closing to the notification area destroys the window; unsaved text keeps it, hidden | accepted | 2026-12-24-close-destroys-the-window |
| D15 | Appearance, controls, tooltips and toasts come from the shared theme-kit | accepted | 2026-12-24-appearance-from-theme-kit |
| D9 | Read-only mode, on by default: `MailService` and `Link` each hold a flag that starts set and refuse changes while it is; `DigestService` carries the setting into both through `Host` | accepted | 2026-12-15-read-only-mode |

## Risks and open questions
- WhatsApp: the client is unofficial and against WhatsApp's terms; the account can be restricted, and a
  protocol change can break the link until the library catches up. `whatsapp-rust` states Windows as
  unqualified; pairing was reached on this machine, but receiving, sending and staying invisible have not
  been tried with a real account. The session keys lie unencrypted in the data folder.
- Google's quota policy from 2027-02-01 treats "external AI agents" on the REST API differently (Standard
  tier limits). Envoy reads a few dozen conversations a day per account, far below those limits; re-read
  the policy before then.
- Reddit: anonymous feed and JSON access is refused (observed 2026-12-15), and whether a new personal API
  client can still be registered is unconfirmed. The Reddit collector is checked only against a stand-in.
- X: reading costs money per post (US$0.005, read 2026-12-15); the daily read limit bounds it. The X
  collector is checked only against a stand-in.
- An unverified Google app in production shows Google's warning screen at sign-in and is capped at 100
  users; acceptable for one owner.
- Message `<style>` blocks are removed, so some newsletters lose layout; inline styles are kept.
- A source can try to steer a model with text written for it. In the pipeline it can only misjudge or
  misdescribe. The Assistant can act on it within its tools and guard; what it changes is recorded and,
  as far as its entry says, can be undone. Summaries are the model's words and can be wrong: every entry links to its source.
- The other risks of the Assistant and the connection are in [security.md](security.md).
