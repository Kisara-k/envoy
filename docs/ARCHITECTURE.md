# Architecture

How the system is, or is planned to be, built. States the current outcome only: reasoning and rejected
alternatives belong in [history/](history/README.md), required behavior in [SPEC.md](SPEC.md), upcoming
work in [PLAN.md](PLAN.md).

Status: implemented <!-- proposed | implemented | partly implemented; PLAN.md says which parts -->
Both libraries, the command line and the window are implemented and checked against stand-ins for Google,
the sources and the model. What has not yet met a real service is listed in PLAN.md.

## Context and scope
Inside: a Windows desktop window, a mail library, a digest library and a command-line program. Outside:
Google (OAuth and the Gmail REST API), the sources being read (feeds, Hacker News' search API, Reddit's
API, the X API, Devpost, watched pages), Anthropic's Messages API, the owner's default browser, Windows
Credential Manager. A future MCP server is a further consumer of the two libraries.

## Overview
A Cargo workspace with five crates. `envoy-mail` owns everything about Gmail. `envoy-whatsapp` owns the
owner's WhatsApp account as a linked device: the connection and the text of messages received.
`envoy-digest` owns sources, collected items, judging, briefs and the schedule decision; it reads mail
through `envoy-mail` and chats from `envoy-whatsapp`'s store as two more sources. `envoy` (`src-tauri`) is a thin Tauri 2 shell that exposes both libraries as commands to a
React 19 front end and runs the schedule while it sits in the notification area. `envoy-cli` runs the same
operations without a window.

A run is a fixed pipeline, and only two of its steps use a language model:

```text
collect (per source, no model) -> merge same stories -> judge (small model, batches)
   -> shortlist per lane (code) -> read shortlisted pages (code) -> compose brief (strong model, one call)
   -> enforce limits and links (code) -> save brief
```

The model has no tools. It receives text and returns JSON that names stories by number; code decides what
is fetched, stored, shown and linked.

## Components
| Component | Responsibility (what it owns, and what it does not) | Location |
|---|---|---|
| `envoy-mail::service` | `MailService`: accounts, list, open, actions, labels. No digest knowledge | `crates/mail/src/service.rs` |
| `envoy-mail` others | `auth` (OAuth), `gmail` (REST), `mime`, `sanitize`, `store` (mail cache), `vault` (`SecretStore`), `model`, `error`, `paths` | `crates/mail/src/` |
| `envoy-whatsapp::store` | `Store` over `whatsapp.db`: message text by chat, which chats have news, whether a session exists. Talks to nothing | `crates/whatsapp/src/store.rs` |
| `envoy-whatsapp::link` | `Link` (cargo feature `link`): pairing by code, receiving, sending a text the owner typed, unlinking. The only module that knows the `whatsapp-rust` client | `crates/whatsapp/src/link.rs` |
| `envoy-digest::service` | `DigestService`, the one programmatic interface for everything that is not mail: sources, runs, items, feedback, opportunities, briefs, settings, keys. Orchestrates the pipeline; no HTTP, SQL or prompt text | `crates/digest/src/service.rs` |
| `sources` | One collector per source kind behind `collect(source) -> Vec<Found>`: `feed` (RSS/Atom), `hn`, `reddit`, `x`, `devpost`, `page`, `mail`, `whatsapp`. The only modules that know a source's wire format | `crates/digest/src/sources/` |
| `text` | HTML to text, link canonicalizing, title similarity, safe page fetch (size, time and host limits) | `crates/digest/src/text.rs` |
| `store` | SQLite `envoy.db`: sources, items, briefs, settings | `crates/digest/src/store.rs` |
| `llm` | `Client::json(model, effort, system, user, schema) -> value + tokens`, with three ways to reach a model chosen by the `engine` setting: the installed Claude Code program run once per request (`claude -p`, no tools, no settings, API keys removed from its environment, so the owner's plan answers), an OpenAI-compatible `chat/completions` endpoint (OpenRouter, Ollama), or Anthropic's Messages API. All ask for JSON by schema. The only module that knows how a model is reached | `crates/digest/src/llm.rs` |
| `judge` | Prompt, schema and batching for judging stories; turns replies into verdicts | `crates/digest/src/judge.rs` |
| `brief` | Shortlisting, page reading for the shortlist, the compose prompt and schema, enforcing limits, Markdown | `crates/digest/src/brief.rs` |
| `schedule` | Pure decision: what is due given the schedule, the clock and the last runs | `crates/digest/src/schedule.rs` |
| `catalog` | The starter list of sources | `crates/digest/src/catalog.rs` |
| Shell | Tauri commands mapping one-to-one onto `MailService` and `DigestService`; the schedule tick, tray icon, notification, autostart, opening URLs. No mail or digest logic | `src-tauri/src/` |
| Command line | `status`, `run`, `brief`, `show`, `sources`, `starters`, `profile`, `key` on the same libraries; the owner's real data unless `--dev` or `ENVOY_HOME` says otherwise | `crates/cli/src/main.rs` |
| Front end | Views and interaction state. Talks to the shell only through `src/core/api.ts` | `src/` |
| Stand-in servers | Fake Google (`crates/mail/tests/support/`), fake sources and model (`crates/digest/tests/support/`) | tests |

## Dependencies
- `front end -> shell -> {envoy-digest, envoy-mail, envoy-whatsapp}`; `envoy-cli -> {envoy-digest,
  envoy-mail, envoy-whatsapp}`; `envoy-digest -> {envoy-mail, envoy-whatsapp}` (for `MailService`,
  `SecretStore`, `paths`, and the chat `Store`); never the reverse. No library depends on Tauri.
- Only the shell enables `envoy-whatsapp`'s `link` feature. The digest library and the command line see
  the store alone, so a collection never needs a connection and two processes never share a session.
- Inside `envoy-digest`: `service -> {sources, judge, brief, schedule, store, llm, text, catalog}`;
  `judge` and `brief` depend on `llm` and `model` only; `sources` depend on `text`, and `sources::mail` on
  `envoy-mail`. Nothing depends on `service`.
- Each outside service is touched in one place: Google in `envoy-mail::{auth, gmail}`, Anthropic in
  `llm`, each source in its collector, WhatsApp in `envoy-whatsapp::link`, Credential Manager in `vault`, SQLite in the three `store` modules.

## Interfaces
| Interface | Provider | Consumers | Contract (where defined) | Stability |
|---|---|---|---|---|
| `MailService` | `envoy-mail` | Shell, `envoy-digest::sources::mail`, command line | `crates/mail/src/service.rs`, `model.rs` | draft |
| `DigestService` | `envoy-digest` | Shell, command line; later an MCP server | `crates/digest/src/service.rs`, `model.rs` | draft |
| `envoy_whatsapp::Store`, `Link` | `envoy-whatsapp` | `Store`: `envoy-digest::sources::whatsapp`, shell, command line. `Link`: shell only | `crates/whatsapp/src/store.rs`, `link.rs`, `model.rs` | draft |
| Tauri commands | Shell | Front end | `src-tauri/src/commands.rs`, `digest_commands.rs` and `whatsapp_commands.rs`, mirrored by hand in `src/core/api.ts` and `types.ts` (change both together) | draft |
| `SecretStore` | `envoy-mail::vault` | both libraries, tests | Trait in `crates/mail/src/vault.rs` | draft |
| `Endpoints` | each library's `model` | collectors, `llm`, `auth`, `gmail`, tests | Base URLs of every outside service; defaults are the real ones, tests point them at stand-ins | stable |

`MailService` operations are unchanged: `oauth_client_ready`, `set_oauth_client`, `sign_in`,
`cancel_sign_in`, `list_accounts`, `remove_account`, `mailbox`, `list_threads`, `get_thread`,
`modify_thread`.

`DigestService` operations: `overview` (today's brief, deadlines, run status, what is still to set up),
`list_briefs`, `get_brief`, `brief_markdown`, `run(what)` with `status`, `run_if_due`, `list_items(filter)`,
`mark_item(id, mark)`, `set_opportunity_status`, `list_sources`, `save_source`, `delete_source`,
`try_source` (collect once without storing), `starter_sources`, `settings`, `save_settings`,
`key_status`, `set_key`, `forget_account(account)`, `set_important(id, yes, no or back to the verdict)`,
`run_messages` (look only at chats that just arrived). Results are plain serializable data and every
future is `Send`.

`Link` operations: `status` (state, the code to scan as rows of cells, counts), `connect`, `disconnect`,
`unlink`, `send_text(chat, text)`. `Store`: `linked`, `record`, `chats`, `chat`, `messages`, `news(since,
groups)`, `tidy`, `clear`.

## Data and state
- Data folder: `%LOCALAPPDATA%\Envoy` (debug builds: `Envoy Dev`); `ENVOY_HOME` overrides it and tests set
  it. SQLite files in WAL mode: `mail.db` (mail cache, unchanged design), `envoy.db`, and for WhatsApp
  `whatsapp.db` (message text) and `whatsapp-session.db` (the linked device's keys, written by the client
  library).
- `envoy.db` tables:
  - `sources(id, kind, name, config json, lane_hint, enabled, every_min, last_run_ms, last_ok_ms, last_error,
    state json)`. `state` is the collector's own memory: a watched page's line hashes, the newest X post
    seen, the mail conversations already read.
  - `items(id, source_id, external_id, url, canon_url, title, author, text, published_ms, found_ms, hash,
    same_as, extra json, judged_ms, lane, score, summary, why, tags json, opp json, mark, opp_status,
    brief_id)` with `UNIQUE(source_id, external_id)`. `same_as` points at the story this item is further
    coverage of. `text` is at most 4,000 characters of plain text. `mark` is one of none, saved,
    dismissed, more, less. `important` is the owner's own mark on a message (null: the verdict decides)
    and `notified` says a message was already reported as important.
  - `briefs(id, day, created_ms, headline, body json, usage json)` with `UNIQUE(day)`; `day` is the local date.
  - `settings(key, value json)`: the owner's settings, the day's counters (stories judged, X posts read),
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
  refresh token per account, `anthropic-key`, `model-key` (the endpoint's), `x-bearer`, `reddit-client` (id and secret).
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
- Composing: per lane the best unjudged-out stories (score at least 6, not dismissed, not in a brief,
  found in the last three days; at most 12 knowledge, 8 opportunity, 8 mail). The pages of the knowledge
  and opportunity shortlist are fetched (at most 2,500 characters each kept). One request returns the
  headline and the chosen entries by story number. Code then drops unknown numbers, cuts to 5, 3 and 5,
  attaches links from the items, removes web and mail addresses from the model's words, accepts an
  opportunity's deadline as read on its page only when the words the model quotes for it are found in the
  fetched page, stores the brief and stamps the items with its id. Pages are never fetched for items that
  came from mail or a chat. When every source failed, or the model cannot be reached, no brief is written.
- Front end state: one small store per area (`src/core/store.ts` for mail, `src/core/digest.ts` for
  everything else). The shell emits `envoy://run` when a run starts, progresses or ends, and
  `envoy://whatsapp` when the link's state changes or a message is stored.

## Cross-cutting concerns
- Errors: each library has one `Error` enum serialized as `{kind, message}`; digest kinds the UI acts
  on: `needs_key`, `needs_setup`, `offline`, `rate_limited`, `busy`, `refused`, `not_found`, `other`.
- Untrusted text: everything collected, and everything the model returns, is shown as plain text. The
  model's reply can select and describe stories, never add a link, a source or an action.
- Security and data flows: see [security.md](security.md).
- Logging: none of item text, mail content, keys or tokens; run reports carry counts, per-source errors
  and token usage only.
- Cost: `Usage` (input and output tokens per model) is summed per run and priced from a table in `llm`.
- Schedule: the shell asks `run_if_due` once a minute. Collection is due when the interval since the
  last one has passed; the brief is due when today has none and the local time is past the set time,
  which also covers a missed morning. A brief that fails is tried again after 15 minutes, then after an
  hour, and after three failures waits for the owner.

## Quality strategy
- N1, R22: `SecretStore` boundary plus tests that scan both database files for keys and tokens.
- N2: mail summaries cached by history id; test counts requests on the stand-in server.
- N5, R21: limits enforced in `service`; tests count stories sent; usage and estimate stored per brief.
- N6: a run saves after each step; tests run without a key and with a failing source.
- Levels: unit tests in `text`, `schedule`, `mime`, `sanitize`; integration tests of both services
  against stand-in HTTP servers (real `reqwest`, real SQLite in a temp folder, in-memory secrets, a
  stand-in for the Messages API); front-end store tests with vitest. No test calls a real service.
  `pnpm verify` runs type-check, lint, format check, vitest, `cargo fmt --check`, clippy and `cargo test`.
- UI checks run the front end in a browser on sample data: `src/core/api.ts` uses a sample backend when it
  is not inside Tauri (dev builds only).

## Runtime and deployment
`pnpm app:build` produces `target/release/envoy.exe` (no installer) and `cargo build --release -p envoy-cli`
produces `envoy-cli.exe`. A git-ignored `Envoy.lnk` in the repository root points at the window. One
window instance at a time; closing the window keeps Envoy in the notification area unless that is
switched off; with autostart on, Windows starts it hidden at sign-in.

## Significant design decisions
Current outcome only; reasoning, alternatives and superseded decisions are in the linked records.
| Id | Decision | Status | History record |
|---|---|---|---|
| D1 | Gmail REST API with desktop OAuth (loopback redirect, PKCE), scope `gmail.modify`, owner's own Cloud project published unverified; not IMAP or app passwords | accepted | 2026-12-10-gmail-rest-api-with-desktop-oauth |
| D2 | Tauri 2 + React shell over window-independent Rust libraries, so a command line and an MCP server can reuse them | accepted | 2026-12-10-tauri-shell-over-core-crate |
| D3 | No local mail replica: fetch on demand, cache by history id | accepted | 2026-12-10-cache-by-history-id |
| D4 | The mail client becomes the digest app Envoy; mail is one source; writing mail is dropped | accepted | 2026-12-15-mail-client-becomes-digest-app |
| D5 | A fixed pipeline with two model steps and no tools for the model, instead of an agent that browses; collected items are kept in an own store | accepted | 2026-12-15-fixed-pipeline-with-two-model-steps |
| D8 | Three model engines behind `llm`; the Claude plan is used only through the owner's own Claude Code program, never by handling its sign-in; no shared model service across apps | accepted | 2026-12-15-model-engines-and-no-shared-service |
| D7 | WhatsApp through an unofficial linked-device client (`whatsapp-rust`), read-mostly: no presence, no receipts, no history, sending only what the owner typed; chats reach the model only when switched on | accepted | 2026-12-15-whatsapp-as-a-linked-device |
| D6 | Reddit and X only through their official APIs with the owner's keys; everything else through feeds and public JSON | accepted | 2026-12-15-social-sources-through-official-apis |
| D9 | Read-only mode, on by default: `MailService` and `Link` each hold a flag that starts set and refuse changes while it is; the shell copies the `read_only` setting into both at start and on save, because neither crate can see the digest settings | accepted | 2026-12-15-read-only-mode |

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
- A source can try to steer the model with text written for it. The model can then only misjudge or
  misdescribe stories; it cannot act. Summaries are the model's words and can be wrong: every entry links
  to its source.
