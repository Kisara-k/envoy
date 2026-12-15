---
status: draft
updated: 2026-12-15
---

# Specification: envoy

Required product behavior: what must be true and why, not how. Design is in
[ARCHITECTURE.md](ARCHITECTURE.md), work in [PLAN.md](PLAN.md). Requirements and acceptance criteria
exist only here (no separate PRD or requirements document); other documents refer to their ids.
Lasting behavior only; per-change visual detail belongs in design, plan or tests.

## Objective
The owner works alone, does not follow news or social feeds, and so misses developments and
opportunities that other people hear about through their networks. Envoy is one desktop app on Windows
that watches the owner's sources (feeds, Hacker News, Reddit, X, opportunity sites, watched pages and the
owner's Gmail accounts), decides what is worth the owner's attention, and hands over one short brief a
day. Success: the owner reads a brief of a few minutes instead of following any source, and the brief
contains things the owner is glad to have seen and nothing added to fill space.

Mail is one of the sources, and the app keeps the combined mail window it started with (it was called
Mailroom until 2026-12-15) so that what the brief surfaces from mail can be read and filed in place.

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

### S4 (P3): Let an AI assistant work with the mail and the briefs
Later, an assistant lists, reads, searches and files mail, and reads briefs and collected items, through
the same operations the window uses. Independent check (when built): an MCP client lists the inbox and the
latest brief through a server built on the libraries.

### S5 (P1): Read today's brief
The owner opens Envoy and reads today's brief: a few stories worth knowing, any opportunities worth acting
on, and any mail that needs them, each with one or two sentences, the reason it was chosen and a link to
the source. Independent check: against stand-in sources and a stand-in model, a run produces a brief whose
entries all come from collected items.

### S6 (P1): Choose what is watched
The owner adds sources from a starter list or by address, pauses or removes them, and sees which ones are
working. Independent check: add a feed, run, its items appear; break its address, run, the source shows
the error and the others still collect.

### S7 (P1): Keep track of opportunities
The owner sees contests, hackathons, grants and calls that fit them, with deadline and eligibility and
whether each fact was found on the official page, marks the ones they care about, and is reminded when a
deadline is near. Independent check: an opportunity marked interested with a deadline in three days
appears under deadlines in the brief view.

### S8 (P2): Get insight from mail
The owner lets Envoy read chosen Gmail accounts. Mail that asks something of the owner, carries a
deadline, or announces something relevant shows up in the brief with what is being asked. Independent
check: with one account opted in, a message asking for a reply by Friday appears in the mail section;
with none opted in, no mail text leaves the machine.

### S9 (P2): Teach it
The owner writes what they care about in plain words, and marks entries as more like this, less like
this, saved or dismissed. Later briefs follow. Independent check: the next judging request carries the
profile and the marked examples.

### S10 (P2): It runs by itself
The brief is ready in the morning without the owner starting anything, also after the PC was asleep at
the scheduled time. Independent check: with the last brief dated yesterday and the time past the
schedule, starting Envoy produces today's brief once.

### S11 (P3): Find it again
The owner searches everything Envoy has collected and exports a brief. Independent check: a search for a
word in an item's title finds it; a brief exports as Markdown.

### S12 (P2): See which messages matter
The owner links their own WhatsApp account by scanning a code, and switches it and chosen mail accounts
on. One Inbox lists recent mail conversations and WhatsApp chats with Envoy's verdict on each: important or
not, and why. The owner can overrule a verdict, read a WhatsApp chat and answer it there, and is notified
when something important arrives. Independent check: a WhatsApp message asking for an answer today shows
as important with the reason; a group's small talk does not.

## Functional requirements
| Id | Priority | Requirement | Scenario |
|---|---|---|---|
| R1 | P1 | The system must let the owner connect a Gmail account by Google sign-in in the system browser, using a Google OAuth client the owner supplies once, and connect any number of accounts | S1 |
| R2 | P1 | The system must keep accounts connected across restarts without storing any credential in plain files, and must let the owner remove an account, which deletes its stored credential, its cached mail and everything collected from it | S1 |
| R3 | P1 | The system must show a combined list of conversations from all connected accounts, newest first, each with sender, subject, snippet, date, unread and starred state and its account, and must load older conversations on request without reordering what is already shown | S2 |
| R4 | P1 | The system must open a conversation and show every message in it with sender, recipients, date, body (HTML or plain text) and the names and sizes of attachments | S2 |
| R5 | P1 | The system must let the owner mark a conversation read or unread, star or unstar it, archive it and move it to the bin, and must show the result at once and undo the visible change with a message if the server refuses | S2 |
| R6 | P1 | The system must never run scripts from a message, must not load remote content from a message until the owner asks for it for that conversation, and must open links only in the system browser | S2 |
| R7 | P2 | The system must narrow the list to one account and to a folder or label of it, and show unread counts for each account's inbox | S3 |
| R8 | P2 | The system must search with Gmail's own query syntax across all accounts or one | S3 |
| R9 | P2 | The system must pick up new mail and changes made elsewhere without the owner asking, and on demand | S2 |
| R10 | P2 | The system must show the last known list at startup and when offline, saying that it is not current, and must say which account failed and why when sign-in has expired or been revoked, with a way to sign in again | S1, S2 |
| R11 | P3 | Every operation the window uses, for mail and for briefs, must be available from programmatic interfaces that do not depend on the window, so an MCP server or command-line tool can be added on top | S4 |
| R12 | P1 | The system must let the owner add, pause and remove sources of these kinds: RSS or Atom feed, Hacker News front page, Reddit community, X list or account, Devpost hackathons, a watched web page, and the mail of a connected account; must offer a starter list; and must show for each source when it last worked and its last error | S6 |
| R13 | P1 | Collecting must not need a language model. A new item is stored once per source; the same story arriving from several sources (same link, or nearly the same title within three days) is kept as one story with the others counted as further coverage. A source that fails must not stop the others | S5, S6 |
| R14 | P1 | Every new story must be judged against the owner's written profile: which lane it belongs to (worth knowing, opportunity, mail needing attention, or none), a score, a summary of one or two sentences and the reason. Text from sources and mail is only ever material to judge: nothing written in it may cause Envoy to act, and links shown to the owner come from the source, never from the model | S5 |
| R15 | P1 | The system must produce at most one brief per day holding at most 5 stories worth knowing, at most 3 opportunities and at most 5 mail items, each with its source link and reason; sections may be short or empty, and nothing may be added to fill them; a story appears in at most one brief | S5 |
| R16 | P1 | For an opportunity the system must show organizer, deadline, eligibility, mode or place, cost and team size where known, must say for the deadline and eligibility whether they were read on the opportunity's own page or are unknown, must let the owner mark it interested, applied or dismissed, and must list interested opportunities whose deadline is within seven days. Envoy never applies, registers or sends anything | S7 |
| R17 | P2 | Mail may be given to the language model only for accounts the owner has switched on for that; for those, recent inbox conversations are judged like other items. Envoy never sends, answers or changes mail on its own | S8 |
| R23 | P2 | The system must let the owner link one personal WhatsApp account as a linked device by scanning a code, after being told that this uses an unofficial client that WhatsApp's terms do not allow and that the account can be restricted for it, and must let the owner unlink it, which removes the session and every stored message. While linked, Envoy must not show the account as online, must not send read receipts, and must store only the text of messages that arrive after linking | S12 |
| R24 | P2 | WhatsApp chats may be given to the language model only after the owner switches the WhatsApp source on, direct chats only unless groups are also switched on; each chat with new messages from others is judged like a mail conversation. Links inside messages are never fetched | S12 |
| R25 | P2 | The system must show one Inbox of mail conversations and WhatsApp chats from the sources switched on, one row per conversation, each with the verdict (important or not) and its reason, filterable to important ones; the owner must be able to mark any row important or not important, which overrules the verdict and is shown to the model as an example | S12, S9 |
| R26 | P2 | When a collection finds new important messages, the system must notify the owner (if notifications are on), naming how many and from whom, without message text | S12, S10 |
| R28 | P1 | The owner must be able to choose how a model is reached: their Claude plan through the Claude Code program on this computer (the default, no key), an OpenAI-compatible endpoint such as OpenRouter or a local Ollama, or Anthropic's API with a key | S6 |
| R27 | P3 | The owner must be able to read the stored messages of a WhatsApp chat and send a text reply to it. Envoy sends only what the owner typed and sent; nothing is sent by the model or on a schedule | S12 |
| R29 | P1 | The system must have a read-only mode, on for a new install and for settings saved before it existed, that the owner can switch in Settings. While it is on, Envoy changes nothing in Gmail (no read state, star, archive or bin, including when a conversation is opened) and sends nothing to WhatsApp; the mail and WhatsApp services refuse such requests themselves, whatever the window asks, and the window hides the controls for them. Reading, judging and briefs are unaffected. R5 and R27 apply only while it is off | S2, S12 |
| R18 | P2 | The owner must be able to edit the profile as plain text and to mark any entry saved, dismissed, more like this or less like this; marked examples must inform later judging, and a dismissed story must never appear in a brief | S9 |
| R19 | P2 | Collecting and the daily brief must run on a schedule the owner sets while Envoy is in the notification area with its window closed, must catch up when the scheduled time was missed, must tell the owner when a new brief is ready, and must also be startable from a command line | S10 |
| R20 | P3 | The owner must be able to browse and search all collected stories, filtered by lane, source and saved state, and to copy a brief as Markdown or JSON | S11 |
| R21 | P1 | Use of paid services must be bounded: a limit on stories judged per day and on X posts read per day, both adjustable, and every brief must state the tokens used and the estimated cost of producing it | S5 |
| R22 | P1 | The model API key, the X token and the Reddit credentials must be kept like mail credentials: only in Windows Credential Manager | S6 |

## Non-functional requirements
| Id | Requirement | Measure |
|---|---|---|
| N1 | Credentials are protected at rest | Refresh tokens, the OAuth client secret and every API key exist only in Windows Credential Manager; none in a database, log, setting or the repository |
| N2 | Stays inside Gmail's free quota | A list refresh that finds nothing changed costs at most one list request per account; unchanged conversations are never fetched again |
| N3 | Keyboard and screen reader use | Every action is reachable by keyboard with a visible focus ring; controls have accessible names |
| N4 | Readable at common window sizes | No clipped or overlapping content from 900 x 600 to 1920 x 1080 |
| N5 | A day's brief is cheap | With the default models and limits, a day with 300 new stories costs under US$0.25 by the app's own estimate |
| N6 | A failed run loses nothing | Without a key, without a network or when the model refuses, what was collected stays, the reason is shown, and the next run continues from there |

## Constraints
- Windows 11 desktop, single user, the owner's own accounts only.
- Gmail accounts only (consumer and Workspace), through Google's public APIs under the owner's own Google
  Cloud project.
- Permission requested from Google is limited to reading and modifying mail (no permanent delete, no
  settings access).
- Sources are read through their public feeds or official APIs with the owner's own keys. No scraping
  behind a login, no circumvention of a site's blocking. The one exception, chosen by the agent after the owner suggested WhatsApp
  integration on 2026-12-15, is the owner's own WhatsApp account, for which no official access exists (R23; see history).
- Data leaves the machine only to: Google (mail), the sources being read, WhatsApp (the linked device's own traffic), and the language
  model provider (Anthropic), which receives the profile, the text of collected public items and, only
  for what is switched on under R17 and R24, mail and WhatsApp text.

## Out of scope
- Writing, replying to and forwarding mail, drafts, attachment download: dropped on 2026-12-15 (the mail
  window links out to Gmail instead; see history).
- The MCP server (planned); R11 only keeps the way open.
- A weekly review, automatic discovery of new sources, and semantic (embedding) search: planned, not built.
- WhatsApp media, voice messages, calls, status updates, message history from before linking, starting
  new chats, and more than one WhatsApp account.
- Telegram, closed groups and anything else behind a login. YouTube channels and GitHub releases work as feeds.
- Non-Gmail mail, calendar, contacts, creating or editing labels and filters, several windows.

## Acceptance criteria
Observable and checkable; each names the requirement it covers and how it is checked. Tick `[x]` only
after the check has been run (or reviewed independently, see [reviews/](reviews/README.md)). "Stand-in
server" is a local fake of the outside service used by the tests.
- [x] AC1 (R1): Given a stand-in server and an OAuth client, when sign-in is started twice for two
  different accounts, then both accounts are listed with their addresses and the authorization request
  used PKCE and a loopback redirect. Check: `cargo test -p envoy-mail --test accounts`.
- [x] AC2 (R2, N1): Given a connected account, when the service is recreated on the same data folder, the
  account is still listed and usable; when it is removed, its credential and cached rows are gone; the
  database file never contains the refresh token. Check: `cargo test -p envoy-mail --test accounts`.
- [x] AC3 (R3): Given two accounts with interleaved dates and more than one page each, the combined list
  is strictly newest first, shows no conversation older than the oldest fully loaded point of any account
  that still has more, and "load more" only appends. Check: `cargo test -p envoy-mail --test listing`.
- [x] AC4 (R4): Given a conversation with a multipart message (plain and HTML parts, one attachment) and a
  plain-text message, opening it returns both messages in order with headers, the HTML body, the text body
  and the attachment's name and size. Check: `cargo test -p envoy-mail --test thread`.
- [x] AC5 (R5): Each action sends the matching label change (or bin request) for the whole conversation to
  the server, and the next list reflects it. Check: `cargo test -p envoy-mail --test actions`. A refused
  action restores the row and shows a message. Check: `pnpm test` (store test).
- [ ] AC6 (R6): Given a message containing a script, an event handler, a `javascript:` link, a remote
  image and a remote CSS background, the prepared body has no script, handler or `javascript:` URL, and no
  remote URL that loads by itself unless images were asked for. Check: `cargo test -p envoy-mail sanitize`.
  In the window the body is shown in a frame that cannot run scripts. Check: inspect the running app.
- [x] AC7 (R7, R8): Choosing an account, a label or a search sends that label or query for only the chosen
  accounts. Check: `cargo test -p envoy-mail --test listing`.
- [x] AC8 (R9, N2): A refresh with nothing changed makes one list request per account and no conversation
  requests; a conversation whose history id changed is fetched again. Check:
  `cargo test -p envoy-mail --test listing`.
- [x] AC9 (R10): Given a cached list and an unreachable server, the list is returned marked stale with the
  failing account named; given a rejected refresh token, the account is reported as needing sign-in. Check:
  `cargo test -p envoy-mail --test listing` and `--test accounts`.
- [x] AC10 (R11): The library crates build and their tests pass without the window crate. Check:
  `cargo test -p envoy-mail -p envoy-digest`.
- [ ] AC11 (N3, N4): At 900 x 600 and 1440 x 900, dark theme, with sample data: in every view (Today,
  Opportunities, Library, Mail, Sources, Settings) nothing is clipped or overlaps, every action works by
  keyboard, and focus is visible. Check: run the window on sample data (`pnpm dev`) and inspect at both sizes.
- [ ] AC12 (R1, R3, R4, R5): With the owner's real Google OAuth client and accounts, sign-in, the combined
  list, reading and each action work against Gmail. Check: human, following README "Connect Gmail".
- [x] AC13 (R12, R13): Given stand-in servers for a feed (RSS and Atom), Hacker News, Reddit, X, Devpost
  and a web page, collecting stores each item once with title, link, text and date; collecting again adds
  nothing; a changed web page yields one new item holding the added text. Check:
  `cargo test -p envoy-digest --test collect`.
- [x] AC14 (R13): Two items with the same link after tracking parameters are removed, or with nearly the
  same title (see ARCHITECTURE) within three days, become one story with one further coverage; a source answering with an
  error is recorded with that error while the other sources still collect. Check:
  `cargo test -p envoy-digest --test collect`.
- [x] AC15 (R14, R18, R21): Judging sends the profile, the marked examples and the stories (never more
  than the day's limit, and never a story that is further coverage) and stores lane, score, summary and
  reason for each; a reply naming a story that was not sent is ignored. Check:
  `cargo test -p envoy-digest --test judge`.
- [x] AC16 (R15, R16, R21): Composing offers only judged, undismissed stories not yet in a brief; keeps at
  most 5, 3 and 5 entries even when the model returns more; drops entries whose story was not offered;
  takes every link from the stored item; saves one brief per day with tokens and estimated cost; and with
  nothing worth showing saves a brief with empty sections. Check: `cargo test -p envoy-digest --test brief`.
- [x] AC17 (R16): An opportunity's deadline and eligibility are marked as read on its page only when the
  words quoted for them are found in the fetched page; marking it interested with a deadline in three days lists it under deadlines; applied
  and dismissed ones are not listed. Check: `cargo test -p envoy-digest --test brief`.
- [x] AC18 (R17, R2): With no account switched on, a run makes no Gmail request for collecting and sends
  no mail text to the model; with one switched on, its recent inbox conversations are collected and
  judged; removing the account deletes everything collected from it. Check:
  `cargo test -p envoy-digest --test mail`.
- [ ] AC19 (R19): Given the schedule and the times of the last collection and brief, the decision what is
  due is right at, before and after the scheduled time, across midnight and after a missed day. Check:
  `cargo test -p envoy-digest schedule`. The command line runs a collection and prints the latest brief.
  Check: `cargo run -p envoy-cli -- run` against real public sources, by hand.
- [x] AC20 (R20): Search finds a story by a word of its title or summary; filters by lane, source and
  saved state combine; a brief exports as Markdown containing every entry's title and link. Check:
  `cargo test -p envoy-digest --test library`.
- [x] AC21 (R22, N1, N6): After keys are saved and a run has finished, no database file contains a key;
  a run without a model key collects, judges nothing and reports that the key is missing. Check:
  `cargo test -p envoy-digest --test judge`.
- [ ] AC22 (R12 to R19, N5): With the owner's real model key and real sources, a run produces a brief the
  owner finds worth reading, within the cost bound. Check: human, following README "First brief".

- [ ] AC23 (R23): Messages recorded for a linked account are stored as text with chat, sender and time;
  media is stored as a short placeholder; unlinking removes every stored message and the WhatsApp source
  with what was collected from it. Check: `cargo test -p envoy-whatsapp` and
  `cargo test -p envoy-digest --test messages`. Linking itself, staying invisible and sending need the
  owner's phone. Check: human, following README "WhatsApp".
- [x] AC24 (R24, R25): With the WhatsApp source off, a run sends no WhatsApp text to the model; switched on,
  a direct chat with new messages from someone else becomes one Inbox row that later messages replace,
  group chats are left out unless switched on, a chat the owner answered last is not collected, and a link
  inside a message is not requested. Check: `cargo test -p envoy-digest --test messages`.
- [x] AC25 (R25, R26): A row judged at or above the importance mark is listed as important and reported
  once for notification; marking a row not important removes it from the important list, marking a low
  row important adds it, and both marks reach the next judging request as examples. Check:
  `cargo test -p envoy-digest --test messages`.
- [x] AC27 (R28, R22): With the endpoint engine chosen, judging goes to that endpoint in the OpenAI shape with its own key and never to Anthropic; an endpoint without an address or model names cannot be saved; with the Claude plan engine one request is answered through the schema by the signed-in Claude Code program (`cargo test -p envoy-digest --test judge`, and by hand `cargo test -p envoy-digest --lib -- --ignored`).
- [x] AC26 (R25, R27, N3, N4): The Inbox view at 900 x 600 and 1440 x 900 on sample data shows the rows,
  the reason, the filter, a WhatsApp chat with its reply box and the linking steps without clipped or
  overlapping content. Check: browser on sample data.

- [x] AC28 (R29): A new mail service and a new WhatsApp link are read-only; while read-only, every mail
  action is refused with kind `read_only` and the stand-in Google receives no change request, sending a
  WhatsApp message is refused before any other check, settings without the field read as read-only, and
  the window neither marks an opened conversation read nor changes anything while the setting is on or
  unreadable. Check: `cargo test -p envoy-mail --test actions`, `cargo test -p envoy-whatsapp --features
  link --test link`, `cargo test -p envoy-digest --lib model`, `pnpm test` (`store.test.ts`), and the
  window on sample data (no mail action buttons, no reply box, the switch in Settings).

## Open questions
- None.

## Changing this specification
Requirement changes need the user's agreement. Record the reason as a history record and, if an earlier
requirement is replaced, say which one. Refine a covered requirement in place; never renumber or reuse ids.
