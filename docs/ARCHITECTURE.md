# Architecture

How the system is, or is planned to be, built. States the current outcome only: reasoning and rejected
alternatives belong in [history/](history/README.md), required behavior in [SPEC.md](SPEC.md), upcoming
work in [PLAN.md](PLAN.md).

Status: implemented <!-- proposed | implemented | partly implemented; PLAN.md says which parts -->
Checked against a stand-in for Google and sample data; the first run against real Gmail is PLAN T1.

## Context and scope
Inside: a Windows desktop window and a mail core library. Outside: Google (OAuth endpoints and the Gmail
REST API), the owner's default browser (sign-in and opening links), Windows Credential Manager. A future
MCP server and command-line tool are further consumers of the core, not part of the window.

## Overview
A Cargo workspace with two crates: `mailroom-core`, a library that owns everything about mail (accounts,
OAuth, Gmail requests, cache, body preparation), and `mailroom` in `src-tauri`, a thin Tauri 2 shell that
exposes the core's operations as commands to a React 19 front end. Mail is not replicated locally: Gmail
stays the source of truth, lists and conversations are fetched on demand and cached in SQLite keyed by
Gmail's per-conversation history id, so unchanged conversations cost nothing to show again.

## Components
| Component | Responsibility (what it owns, and what it does not) | Location |
|---|---|---|
| `service` | The one programmatic interface (`MailService`): accounts, list, open, actions, labels. Combines accounts, merges lists, decides cache use. No HTTP or SQL details | `crates/core/src/service.rs` |
| `auth` | OAuth 2.0 for a desktop app: PKCE, loopback listener, code exchange, refresh, revoke; access tokens held in memory only | `crates/core/src/auth.rs` |
| `gmail` | Typed Gmail REST calls (profile, labels, threads list/get/modify/trash) with retry on rate limits. The only module that knows Gmail's JSON | `crates/core/src/gmail.rs` |
| `mime` | Turns a Gmail message payload into headers, text body, HTML body and attachment list | `crates/core/src/mime.rs` |
| `sanitize` | Makes message HTML safe to show; removes or holds back remote content | `crates/core/src/sanitize.rs` |
| `store` | SQLite cache: accounts, conversation summaries, full conversations, last list per view | `crates/core/src/store.rs` |
| `vault` | `SecretStore` trait; Credential Manager implementation and an in-memory one for tests | `crates/core/src/vault.rs` |
| `model`, `error`, `paths` | Shared types (serializable), error type with a stable `kind`, data folder choice | `crates/core/src/` |
| Shell | Tauri commands mapping one-to-one onto `MailService`, opening URLs, app lifecycle. No mail logic | `src-tauri/src/` |
| Front end | Views and interaction state. Talks to the shell only through `src/core/api.ts` | `src/` |
| Stand-in server | Fake Google endpoints for tests | `crates/core/tests/support/` |

## Dependencies
- `front end -> shell -> mailroom-core`; inside the core `service -> {auth, gmail, store, mime, sanitize, vault}`,
  `gmail -> auth` for tokens. No module depends on `service`, and the core never depends on Tauri.
- Google is touched only in `auth` and `gmail`; Credential Manager only in `vault`; SQLite only in
  `store`; the browser only in the shell.

## Interfaces
| Interface | Provider | Consumers | Contract (where defined) | Stability |
|---|---|---|---|---|
| `MailService` | `mailroom-core` | Shell; later an MCP server and CLI | Public methods and `model` types in `crates/core/src/service.rs`, `model.rs` | draft |
| Tauri commands | Shell | Front end | `src-tauri/src/commands.rs`, mirrored by hand in `src/core/api.ts` (change both together) | draft |
| `SecretStore` | `vault` | `auth`, `service`, tests | Trait in `crates/core/src/vault.rs` | draft |
| Endpoints | `Endpoints` struct (auth, token, revoke, API base URLs) | `auth`, `gmail`, tests | `crates/core/src/model.rs`; defaults are Google's | stable |

`MailService` operations: `oauth_client_ready`, `set_oauth_client`, `sign_in(hint, open)` (one call for the
whole browser flow: `open` is handed the URL to show, and the call ends on success, refusal,
`cancel_sign_in` or after five minutes; only one runs at a time), `list_accounts`, `remove_account`,
`mailbox(account)` (inbox unread count and labels), `list_threads(view, cursor)`,
`get_thread(account, id, show_remote)`, `modify_thread(account, id, action)`.
A view is `{account?, label?, query?}`. `list_threads` returns rows, an opaque cursor, a `stale` flag and
one entry per account that failed, so healthy accounts are still listed. All results are plain
serializable data, which is what an MCP tool needs. Every future the service returns is `Send`.

## Data and state
- Data folder: `%LOCALAPPDATA%\Mailroom` (`mailroom.db`, SQLite, WAL). `MAILROOM_HOME` overrides it; tests
  and dev runs set it so they never touch real data. The debug build uses `Mailroom Dev`.
- Tables: `accounts(id, email, added_at, needs_sign_in)`, `thread_summary(account_id, thread_id,
  history_id, json)`, `thread_full(account_id, thread_id, history_id, json)`,
  `list_cache(view_key, json, fetched_at)`. Everything except `accounts` is rebuildable; schema changes bump
  `PRAGMA user_version` and drop the cache tables. `secure_delete` is on, so removed mail does not linger
  in the file.
- Secrets in Credential Manager under service `mailroom` (`mailroom-dev` in debug builds): one entry for
  the OAuth client (id and secret) and one refresh token per account. Never in SQLite or logs.
- Combined list: each account is paged separately (Gmail page tokens, 25 rows). The service merges by the
  date of the newest message carrying the view's label and returns only conversations that no account with
  pages left could still overtake, plus an opaque cursor holding the page tokens and the ids of held-back
  rows. A refresh always reloads the first page and resets the cursor.
- Front end state: one small store (`src/core/store.ts`: current view, list, open conversation);
  optimistic updates for actions, undone with a notice when the server refuses. The front end owns
  polling: it reloads the list every minute while the window is visible.

## Cross-cutting concerns
- Errors: one `Error` enum serialized as `{kind, message, account?}`; kinds the UI acts on: `needs_client`,
  `needs_sign_in`, `offline`, `rate_limited`, `not_found`, `other`.
- Security: see [security.md](security.md) (scopes, token handling, message rendering, CSP).
- Logging: none of message content or tokens; errors carry Google's status and reason only.
- Configuration: none beyond the OAuth client; endpoints are injectable for tests only.

## Quality strategy
- N1: `SecretStore` boundary plus a test that scans the database file for the token (AC2).
- N2: summaries cached by history id; test counts requests on the stand-in server (AC8).
- N3, N4: checked on the running front end with sample data (AC11).
- Levels: unit tests in `mime`, `sanitize`, list merging; integration tests of `MailService` against the
  stand-in HTTP server (real `reqwest`, real SQLite in a temp folder, in-memory secrets); front-end store
  tests with vitest. Google itself is never called by tests. `pnpm verify` runs type-check, lint, format
  check, vitest, `cargo fmt --check`, clippy and `cargo test`.
- UI checks run the front end in a browser on sample data: `src/core/api.ts` uses a sample backend when it
  is not inside Tauri (dev builds only).

## Runtime and deployment
`pnpm app:build` produces `target/release/mailroom.exe` (no installer). A git-ignored `Mailroom.lnk` in
the repository root points at it. One instance at a time.

## Significant design decisions
Current outcome only; reasoning, alternatives and superseded decisions are in the linked records.
| Id | Decision | Status | History record |
|---|---|---|---|
| D1 | Gmail REST API with desktop OAuth (loopback redirect, PKCE), scope `gmail.modify`, owner's own Cloud project published unverified; not IMAP or app passwords | accepted | 2026-12-10-gmail-rest-api-with-desktop-oauth |
| D2 | Tauri 2 + React shell over a window-independent Rust core crate, so an MCP server can reuse the core | accepted | 2026-12-10-tauri-shell-over-core-crate |
| D3 | No local mail replica: fetch on demand, cache by history id | accepted | 2026-12-10-cache-by-history-id |

## Risks and open questions
- Google's quota policy from 2027-02-01 treats "external AI agents" on the REST API differently (Standard
  tier limits). Personal use is far below those limits; revisit when the MCP server is built (M3).
- An unverified app in production shows Google's warning screen at sign-in and is capped at 100 users;
  acceptable for one owner.
- Message `<style>` blocks are removed, so some newsletters lose layout; inline styles are kept.
