---
status: draft
updated: 2026-12-10
---

# Specification: mailroom

Required product behavior: what must be true and why, not how. Design is in
[ARCHITECTURE.md](ARCHITECTURE.md), work in [PLAN.md](PLAN.md). Requirements and acceptance criteria
exist only here (no separate PRD or requirements document); other documents refer to their ids.
Lasting behavior only; per-change visual detail belongs in design, plan or tests.

## Objective
The owner uses several Gmail accounts and has to switch between them in the browser to keep up. Mailroom
is one desktop window on Windows where the mail of all those accounts is read and kept tidy. Success: the
owner opens one app, sees what is new across every account, and can read and file it without opening Gmail.
A second aim is that the same mail operations can later be offered to an AI assistant without rewriting
them.

## Users and scenarios
Prioritized journeys. A P1 scenario delivered alone must be a usable result.

### S1 (P1): Connect accounts
The owner adds each Gmail account by signing in with Google in the browser. Accounts stay connected across
restarts and can be removed. Independent check: add two accounts against the stand-in server, restart, both
are still listed.

### S2 (P1): Triage one combined inbox
The owner sees the newest conversations of all accounts in one list, each marked with its account, opens
one to read it, and marks it read or unread, stars, archives or deletes it. Independent check: with two
accounts connected, the list interleaves both by date and each action changes the conversation on the
server.

### S3 (P2): Look in one account, a label, or search
The owner narrows the list to one account, to a folder or label (Inbox, Starred, Sent, Drafts, All mail,
Spam, Bin, own labels), or to a Gmail search. Independent check: each choice shows only matching
conversations.

### S4 (P3): Let an AI assistant work with the mail
Later, an assistant lists, reads, searches and files mail through the same operations the window uses.
Independent check (when built): an MCP client lists the inbox through a server built on the core.

## Functional requirements
| Id | Priority | Requirement | Scenario |
|---|---|---|---|
| R1 | P1 | The system must let the owner connect a Gmail account by Google sign-in in the system browser, using a Google OAuth client the owner supplies once, and connect any number of accounts | S1 |
| R2 | P1 | The system must keep accounts connected across restarts without storing any credential in plain files, and must let the owner remove an account, which deletes its stored credential and cached mail | S1 |
| R3 | P1 | The system must show a combined list of conversations from all connected accounts, newest first, each with sender, subject, snippet, date, unread and starred state and its account, and must load older conversations on request without reordering what is already shown | S2 |
| R4 | P1 | The system must open a conversation and show every message in it with sender, recipients, date, body (HTML or plain text) and the names and sizes of attachments | S2 |
| R5 | P1 | The system must let the owner mark a conversation read or unread, star or unstar it, archive it and move it to the bin, and must show the result at once and undo the visible change with a message if the server refuses | S2 |
| R6 | P1 | The system must never run scripts from a message, must not load remote content from a message until the owner asks for it for that conversation, and must open links only in the system browser | S2 |
| R7 | P2 | The system must narrow the list to one account and to a folder or label of it, and show unread counts for each account's inbox | S3 |
| R8 | P2 | The system must search with Gmail's own query syntax across all accounts or one | S3 |
| R9 | P2 | The system must pick up new mail and changes made elsewhere without the owner asking, and on demand | S2 |
| R10 | P2 | The system must show the last known list at startup and when offline, saying that it is not current, and must say which account failed and why when sign-in has expired or been revoked, with a way to sign in again | S1, S2 |
| R11 | P3 | Every mail operation the window uses must be available from one programmatic interface that does not depend on the window, so an MCP server or command-line tool can be added on top | S4 |

## Non-functional requirements
| Id | Requirement | Measure |
|---|---|---|
| N1 | Credentials are protected at rest | Refresh tokens and the OAuth client secret exist only in Windows Credential Manager; no token in the database, logs, settings or repository |
| N2 | Stays inside Gmail's free quota | A list refresh that finds nothing changed costs at most one list request per account; unchanged conversations are never fetched again |
| N3 | Keyboard and screen reader use | Every action is reachable by keyboard with a visible focus ring; controls have accessible names |
| N4 | Readable at common window sizes | No clipped or overlapping content from 900 x 600 to 1920 x 1080 |

## Constraints
- Windows 11 desktop, single user, the owner's own accounts only.
- Gmail accounts only (consumer and Workspace). Access through Google's public APIs under the owner's own
  Google Cloud project; nothing is sent to any server other than Google's.
- Permission requested from Google is limited to reading and modifying mail (no permanent delete, no
  settings access).

## Out of scope
- Writing, replying to and forwarding mail, and drafts editing (planned, see PLAN M2).
- Downloading attachments and showing inline images that are attached to the message (planned, M2).
- The MCP server itself (planned, M3); R11 only keeps the way open.
- Non-Gmail providers, calendar, contacts, notifications in the system tray, offline full-text search,
  creating or editing labels and filters, several windows.

## Acceptance criteria
Observable and checkable; each names the requirement it covers and how it is checked. Tick `[x]` only
after the check has been run (or reviewed independently, see [reviews/](reviews/README.md)). "Stand-in
server" is the local fake of Google's endpoints used by the tests.
- [x] AC1 (R1): Given a stand-in server and an OAuth client, when sign-in is started twice for two
  different accounts, then both accounts are listed with their addresses and the authorization request
  used PKCE and a loopback redirect. Check: `cargo test -p mailroom-core --test accounts`.
- [x] AC2 (R2, N1): Given a connected account, when the service is recreated on the same data folder, the
  account is still listed and usable; when it is removed, its credential and cached rows are gone; the
  database file never contains the refresh token. Check: `cargo test -p mailroom-core --test accounts`.
- [x] AC3 (R3): Given two accounts with interleaved dates and more than one page each, the combined list
  is strictly newest first, shows no conversation older than the oldest fully loaded point of any account
  that still has more, and "load more" only appends. Check: `cargo test -p mailroom-core --test listing`.
- [x] AC4 (R4): Given a conversation with a multipart message (plain and HTML parts, one attachment) and a
  plain-text message, opening it returns both messages in order with headers, the HTML body, the text body
  and the attachment's name and size. Check: `cargo test -p mailroom-core --test thread`.
- [x] AC5 (R5): Each action sends the matching label change (or bin request) for the whole conversation to
  the server, and the next list reflects it. Check: `cargo test -p mailroom-core --test actions`. A refused
  action restores the row and shows a message. Check: `pnpm test` (store test).
- [ ] AC6 (R6): Given a message containing a script, an event handler, a `javascript:` link, a remote
  image and a remote CSS background, the prepared body has no script, handler or `javascript:` URL, and no
  remote URL that loads by itself unless images were asked for. Check: `cargo test -p mailroom-core sanitize`.
  In the window the body is shown in a frame that cannot run scripts. Check: inspect the running app.
- [x] AC7 (R7, R8): Choosing an account, a label or a search sends that label or query for only the chosen
  accounts. Check: `cargo test -p mailroom-core --test listing`.
- [x] AC8 (R9, N2): A refresh with nothing changed makes one list request per account and no conversation
  requests; a conversation whose history id changed is fetched again. Check:
  `cargo test -p mailroom-core --test listing`.
- [x] AC9 (R10): Given a cached list and an unreachable server, the list is returned marked stale with the
  failing account named; given a rejected refresh token, the account is reported as needing sign-in. Check:
  `cargo test -p mailroom-core --test listing` and `--test accounts`.
- [x] AC10 (R11): The core crate builds and its tests pass without the window crate. Check:
  `cargo test -p mailroom-core`.
- [x] AC11 (N3, N4): At 900 x 600 and 1440 x 900, dark theme, with sample data: nothing is clipped or
  overlaps, the list, reader and every action work by keyboard, and focus is visible. Check: run the
  window on sample data (`pnpm dev`) and inspect at both sizes.
- [ ] AC12 (R1, R3, R4, R5): With the owner's real Google OAuth client and accounts, sign-in, the combined
  list, reading and each action work against Gmail. Check: human, following README "Connect Gmail".

## Open questions
- None.

## Changing this specification
Requirement changes need the user's agreement. Record the reason as a history record and, if an earlier
requirement is replaced, say which one. Refine a covered requirement in place; never renumber or reuse ids.
