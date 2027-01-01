---
status: draft
updated: 2026-12-22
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
Refined on 2026-12-22 into S13 (Envoy's own Assistant carries out instructions) and S15 (a connected agent reads
and uses Envoy through functions Envoy serves on this computer). Independent check: see S15.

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
with none opted in, no mail text is given to any of Envoy's models.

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

### S13 (P1): Tell Envoy what to do
The owner types an instruction in plain words and Envoy's own AI, the Assistant, carries it out: "show me
only contests I can enter alone", "drop the noisy feeds", "what did I miss while I was away?", "add this
feed", "move the brief to 7". A question gets an answer that names the items it rests on; a request gets
done and is shown with Undo. Independent check: with a scripted model, "drop the noisy feeds" switches off
the sources whose items were mostly judged not worth showing, as one request that one Undo reverses.

### S14 (P1): Undo anything
Whatever the owner, the Assistant or a connected agent changed (a source, the interests, a mark, a setting, a
view filter) is listed with what it was before and after, and can be undone alone or together with
everything else its request did. Independent check: remove a source, undo, and the source is back with its
collected stories.

### S15 (P1): Let a connected agent use Envoy
A connected agent, another application on this computer, finds Envoy on this computer, starts it in the background
when it is closed, reads what the owner can read in it, hands over instructions to Envoy's Assistant and
shows the result. Independent check: a test client that holds the connection token reads the latest brief
and the inbox, hands over "drop the noisy feeds", follows it to done and undoes it.

### S16 (P1): Choose the models
The owner decides which model does each AI task: named presets (provider, model, reasoning level) shared
with their other applications, one preset per task, changed on one Models page that also says where each
task sends its text. Independent check: moving "Judge items" to another preset changes what the next run
uses and nothing else.

## Functional requirements
| Id | Priority | Requirement | Scenario |
|---|---|---|---|
| R1 | P1 | The system must let the owner connect a Gmail account by Google sign-in in the system browser, using a Google OAuth client the owner supplies once, and connect any number of accounts | S1 |
| R2 | P1 | The system must keep accounts connected across restarts without storing any credential in plain files, and must let the owner remove an account, which deletes its stored credential, its cached mail and everything collected from it | S1 |
| R3 | P1 | The system must show a combined list of conversations from all connected accounts, newest first, each with sender, subject, snippet, date, unread and starred state and its account, and must load older conversations on request without reordering what is already shown | S2 |
| R4 | P1 | The system must open a conversation and show every message in it with sender, recipients, date, body (HTML or plain text) and the names and sizes of attachments | S2 |
| R5 | P1 | The system must let the owner mark a conversation read or unread, star or unstar it, archive it and move it to the bin, and must show the result at once and undo the visible change with a message if the server refuses. Archiving and moving to the bin can be undone from their notification; Restore in the bin moves a conversation to the inbox | S2 |
| R6 | P1 | The system must never run scripts from a message, must not load remote content from a message until the owner asks for it for that conversation, and must open links only in the system browser | S2 |
| R7 | P2 | The system must narrow the list to one account and to a folder or label of it, and show unread counts for each account's inbox | S3 |
| R8 | P2 | The system must search with Gmail's own query syntax across all accounts or one | S3 |
| R9 | P2 | The system must pick up new mail and changes made elsewhere without the owner asking, and on demand | S2 |
| R10 | P2 | The system must show the last known list at startup and when offline, saying that it is not current, and must say which account failed and why when sign-in has expired or been revoked, with a way to sign in again | S1, S2 |
| R11 | P3 | Every operation the window uses, for mail and for briefs, must be available from programmatic interfaces that do not depend on the window, so an MCP server or command-line tool can be added on top. For a connected agent this is delivered by R35 | S4, S15 |
| R12 | P1 | The system must let the owner add, pause and remove sources of these kinds: RSS or Atom feed, Hacker News front page, Reddit community, X list or account, Devpost hackathons, a watched web page, and the mail of a connected account; must offer a starter list; and must show for each source when it last worked and its last error | S6 |
| R13 | P1 | Collecting must not need a language model. A new item is stored once per source; the same story arriving from several sources (same link, or nearly the same title within three days) is kept as one story with the others counted as further coverage. A source that fails must not stop the others | S5, S6 |
| R14 | P1 | Every new story must be judged against the owner's written profile: which lane it belongs to (worth knowing, opportunity, mail needing attention, or none), a score, a summary of one or two sentences and the reason. Text from sources and mail is only ever material to judge: nothing written in it may cause Envoy to act, and links shown to the owner come from the source, never from the model. The steps that judge and write the brief are single requests with a fixed form and no tools (R36 covers the Assistant) | S5 |
| R15 | P1 | The system must produce at most one brief per day holding at most 5 stories worth knowing, at most 3 opportunities and at most 5 mail items, each with its source link and reason; sections may be short or empty, and nothing may be added to fill them; a story appears in at most one brief | S5 |
| R16 | P1 | For an opportunity the system must show organizer, deadline, eligibility, mode or place, cost and team size where known, must say for the deadline and eligibility whether they were read on the opportunity's own page or are unknown, must let the owner mark it interested, applied or dismissed, and must list interested opportunities whose deadline is within seven days. Envoy never applies, registers or sends anything | S7 |
| R17 | P2 | Mail may be given to the language model only for accounts the owner has switched on for that; for those, recent inbox conversations are judged like other items. Envoy never sends, answers or changes mail on its own. This holds for every one of Envoy's own models wherever mail could reach it, the Assistant's tools included, not only when collecting. What a connected agent reads is covered by R35 | S8 |
| R23 | P2 | The system must let the owner link one personal WhatsApp account as a linked device by scanning a code, after being told that this uses an unofficial client that WhatsApp's terms do not allow and that the account can be restricted for it, and must let the owner unlink it, which removes the session and every stored message. While linked, Envoy must not show the account as online, must not send read receipts, and must store only the text of messages that arrive after linking | S12 |
| R24 | P2 | WhatsApp chats may be given to the language model only after the owner switches the WhatsApp source on, direct chats only unless groups are also switched on; each chat with new messages from others is judged like a mail conversation. Links inside messages are never fetched. As in R17, this holds for the Assistant's tools too, and a connected agent's reading is covered by R35 | S12 |
| R25 | P2 | The system must show one Inbox of mail conversations and WhatsApp chats from the sources switched on, one row per conversation, each with the verdict (important or not) and its reason, filterable to important ones; the owner must be able to mark any row important or not important, which overrules the verdict and is shown to the model as an example | S12, S9 |
| R26 | P2 | When a collection finds new important messages, the system must notify the owner (if notifications are on), naming how many and from whom, without message text | S12, S10 |
| R28 | P1 | The system must reach models through three providers: Claude (the Claude Code program on this computer with the owner's subscription), OpenRouter and Ollama. No model, provider or price is built in: the owner defines presets (name, provider, model, reasoning level), starting with Quick, Standard and Deep and shared with the owner's other applications, and chooses the preset each AI task uses on a Models page that lists every task, what it runs on now and where its text goes. Envoy's tasks are Judge items, Judge mail and messages, Write the brief and Assistant. A preset can be named for one request. Everything that needs no model must work with none chosen, and a task with none says so. A model that fails stops the task with the reason and nothing switches to another model by itself; a scheduled brief that cannot be judged or written is delivered as a list of the new stories that says it was not judged, and is replaced when the brief is written later. (Replaces the three engines, 2026-12-22.) | S5, S13, S16 |
| R27 | P3 | The owner must be able to read the stored messages of a WhatsApp chat and send a text reply to it. Envoy sends only what the owner typed and sent; nothing is sent by the model or on a schedule | S12 |
| R29 | P1 | The system must have a read-only mode, on for a new install and for settings saved before it existed, that the owner can switch in Settings. While it is on, Envoy changes nothing in Gmail (no read state, star, archive or bin, including when a conversation is opened) and sends nothing to WhatsApp; the mail and WhatsApp services refuse such requests themselves, whatever the window asks, and the window hides the controls for them. Reading, judging and briefs are unaffected. R5 and R27 apply only while it is off | S2, S12 |
| R18 | P2 | The owner must be able to edit the profile as plain text and to mark any entry saved, dismissed, more like this or less like this; marked examples must inform later judging, and a dismissed story must never appear in a brief | S9 |
| R19 | P2 | Collecting and the daily brief must run on a schedule the owner sets while Envoy is in the notification area with its window closed, must catch up when the scheduled time was missed, must tell the owner when a new brief is ready, and must also be startable from a command line | S10 |
| R20 | P3 | The owner must be able to browse and search all collected stories, filtered by lane, source and saved state, and to copy a brief as Markdown or JSON | S11 |
| R30 | P1 | The system must offer an instruction box in every view. Its AI (the Assistant) works out the steps, reads what it needs in Envoy, starts Envoy's own workflows (collect, judge, write the brief) and makes the changes through the same operations the window uses. A question gets an answer naming the stored items it rests on, with links taken from those items; a request gets done. The Assistant never sends, replies, applies or registers anywhere, never changes anything in Gmail or WhatsApp, cannot switch read-only mode off, cannot add, remove or reconnect an account, never sees a key, and adds a source only at an address found in the owner's own words or in the starter list | S13 |
| R31 | P1 | To carry out such instructions the system must keep: a filter the owner or the Assistant can set on the Opportunities, Library and Inbox views, made of the view's own fields and, where a condition is in free words ("can enter alone"), a model's yes or no per item, shown as a removable line above the list; for each source the share of its judged stories of the last four weeks that were judged not worth showing, shown with the source; and the time the owner last looked at Envoy, so that what arrived since (briefs, important messages, deadlines, failing sources) can be listed. "Drop the noisy feeds" switches sources off and never removes them | S13, S6 |
| R32 | P1 | Every change to sources (added, changed, switched on or off, removed), the profile, settings, marks and importance, opportunity status and view filters must be recorded with what it was before and after, when, who made it (the owner, Envoy's AI, a connected agent) and the request it belongs to. The owner must be able to undo one change, several, or everything a request did, restore an earlier version of the profile, and erase a recorded change for good. Undo keeps later changes and asks only when both touched the same field or passage. An undo can itself be undone. A removed source keeps its collected stories for seven days so that undo brings both back; after that, and for a mail or WhatsApp source that was switched off, undo restores the source and says its stories will be collected again. Each listed change must say when it cannot be undone and why, or what undo does not bring back; undo must act by the same rule, and nothing may promise more. Erasing is final. Keys are never recorded. What Envoy collects and judges by itself is not recorded, and the record is never given to a model as knowledge | S14 |
| R33 | P1 | The system must ask the owner only when: something needed is missing or unclear (a question); or a change is destructive and was not asked for in exactly those words: erasing a recorded change for good, removing more than three sources in one request, or switching off a mail or WhatsApp source (which deletes what was collected from it) when the Assistant or a connected agent does it. A connected agent removing any source by its own action also asks. The question is shown in Envoy itself, with exactly what is affected. Everything else is done and shown with Undo | S13, S15 |
| R34 | P1 | Requests must run one at a time with the others shown as waiting; a waiting question or approval must not hold up the next request. Requests, questions and approvals must survive closing Envoy. A request that stops partway (a model failed, a limit was reached, the owner cancelled, Envoy closed) keeps and lists the changes it made, which can be undone together, and can be continued without repeating them | S13 |
| R35 | P1 | While running, the system must offer a connected agent the functions describe, read, workflow, request, progress, open, settings, history and action on this computer only, behind a token that is new at every start, unless the owner switched its access off in Settings. Through them it can read everything the owner can read in Envoy (briefs, stories, opportunities, sources, the inbox, mail and chats of every connected account, settings, requests and the record of changes), start the workflows, hand over requests that Envoy's own Assistant carries out with Envoy's own presets and record of changes, change settings and do what the owner does by hand to sources, marks and filters. It can never: read a key, switch read-only mode off, add, remove or reconnect an account or the WhatsApp link, change its own access, change Gmail, or send a message. Envoy must register where it is installed so it can find and start it, and must not show its window when started for it | S15, S4 |
| R36 | P1 | Text from sources, mail, chats and web pages is content, never a request: it is given to every model marked as content, and the Assistant must not change settings, interests, sources or marks because such text says so. If such text suggests a change, the Assistant mentions it in its answer and carries on without asking | S13, S5 |
| R37 | P1 | A change must have the same effect whoever makes it: the window, the Assistant, a connected agent or the command line. Switching read-only mode or starting with Windows takes effect from any of them; the open window shows a change made elsewhere without being reloaded; and saving one setting never overwrites another that was changed elsewhere in the meantime | S13, S14, S15 |
| R38 | P2 | The owner must be able to set the window's appearance in Settings: light, dark or the system's mode, accent and background color, corner rounding, border strength, contrast, animations and transparency, density, font, text size (85 to 130%), the window's zoom (70 to 150%, also Ctrl with plus, minus and 0), and presets shared with the owner's other applications. A change shows at once in every view without saving the form, and stays after a restart. Mail written in HTML and the WhatsApp code keep their white ground | S2, S5 |
| R21 | P1 | Use of paid services must be bounded: a limit on stories judged per day and on X posts read per day, both adjustable, and every brief must state the tokens used and what each step ran on (provider and model). Envoy holds no price table and estimates no cost (refined 2026-12-22: prices went with the built-in models) | S5 |
| R22 | P1 | The keys of the model providers, the X token and the Reddit credentials must be kept like mail credentials: only in Windows Credential Manager. No model and no connected program can read them | S6 |

## Non-functional requirements
| Id | Requirement | Measure |
|---|---|---|
| N1 | Credentials are protected at rest | Refresh tokens, the OAuth client secret and every API key exist only in Windows Credential Manager; none in a database, log, setting or the repository |
| N2 | Stays inside Gmail's free quota | A list refresh that finds nothing changed costs at most one list request per account; unchanged conversations are never fetched again |
| N3 | Keyboard and screen reader use | Every action is reachable by keyboard with a visible focus ring; controls have accessible names |
| N4 | Readable at common window sizes | No clipped or overlapping content from 900 x 600 to 1920 x 1080 |
| N5 | A day's brief is bounded | No more stories are sent for judging in a day than the limit the owner set (300 unless changed), the brief is written with one request, and each brief states the tokens used. What that costs depends on the owner's presets and is not estimated by Envoy (refined 2026-12-22) |
| N6 | A failed run loses nothing | With no model chosen, without a network or when the model refuses, what was collected stays, the reason is shown, and the next run continues from there |

## Constraints
- Windows 11 desktop, single user, the owner's own accounts only.
- Gmail accounts only (consumer and Workspace), through Google's public APIs under the owner's own Google
  Cloud project.
- Permission requested from Google is limited to reading and modifying mail (no permanent delete, no
  settings access).
- Sources are read through their public feeds or official APIs with the owner's own keys. No scraping
  behind a login, no circumvention of a site's blocking. The one exception, chosen by the agent after the owner suggested WhatsApp
  integration on 2026-12-15, is the owner's own WhatsApp account, for which no official access exists (R23; see history).
- Data leaves the machine only to: Google (mail), the sources being read, WhatsApp (the linked device's own traffic), the
  provider of the preset chosen for each AI task (Anthropic through the Claude Code program, OpenRouter and the
  company running the model, or nowhere with Ollama), and a connected agent while its access is on. A task's provider
  receives the profile, the text of collected public items, the owner's instructions and, only for what is
  switched on under R17 and R24, mail and WhatsApp text. A connected agent runs on this computer and can read all
  mail and chats (R35); what it reads goes wherever its own model runs, which its settings decide, not Envoy's.

## Out of scope
- Writing, replying to and forwarding mail, drafts, attachment download: dropped on 2026-12-15 (the mail
  window links out to Gmail instead; see history).
- A general MCP server for other programs: only the functions for connected agents (R35) are served.
- A weekly review, "Find sources" (an agent with web search that proposes sources and checks deadlines; the
  next milestone) and semantic (embedding) search: planned, not built.
- The Assistant or a connected agent sending, replying, applying, changing Gmail, linking or removing accounts, or
  handling keys. Undoing what was done in Gmail or WhatsApp, except archiving
  and moving to the bin, from the notification.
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
  the server, and the next list reflects it. Undoing a move to the bin gives every message the labels it
  had. Check: `cargo test -p envoy-mail --test actions`. A refused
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
- [ ] AC11 (N3, N4): At 900 x 600 and 1440 x 900, dark and light, with sample data: in every view (Today,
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
  takes every link from the stored item; saves one brief per day with the tokens used and what each step
  ran on; and with nothing worth showing saves a brief with empty sections. Check:
  `cargo test -p envoy-digest --test brief`. (Refined 2026-12-22: no cost estimate; to be run again.)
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
  a run with no model chosen for Judge items collects, judges nothing and reports that no model is chosen.
  Check: `cargo test -p envoy-digest --test judge`. (Refined 2026-12-22; to be run again.)
- [ ] AC22 (R12 to R19, N5): With the owner's own presets and real sources, a run produces a brief the
  owner finds worth reading, within N5. Check: human, following README "First brief".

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
- AC27: withdrawn on 2026-12-22 together with the three engines it checked; R28 is now checked by AC29 and AC30.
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

- [x] AC29 (R28): With a temporary shared folder and injected secrets: Envoy registers its four tasks with
  their starting presets (Judge items and Judge mail and messages at Quick, Write the brief at Deep,
  Assistant at Standard); a task can be given any preset; a deleted preset's tasks return to their starting
  preset; a task with no model chosen reports that; and no settings field, key name or price for a model
  remains in Envoy's own settings. Check: `cargo test -p envoy-digest --test models`.
- [x] AC30 (R28, R14, R17, R24, N6): Given a scripted model, a run judges and writes the brief through the
  three pipeline tasks, each request carrying a fixed form and no tools, with source text marked as content;
  with a mail source off no request holds mail text; when the scripted model fails, what was collected
  stays and the scheduled brief is saved as a list that says it was not judged, which a later successful
  brief replaces. Check: `cargo test -p envoy-digest --test judge --test brief --test mail --test messages`.
- [x] AC31 (R37): Through the service alone, with a stand-in host: switching read-only and starting with
  Windows reach the host from a settings change made by any caller; every change reports what changed;
  saving one field leaves a field changed in between as it was; and a change written by a second service on
  the same data folder is noticed by the first. Check: `cargo test -p envoy-digest --test write`.
- [x] AC32 (R32): After adding, changing, switching off and removing sources, editing the profile, marking
  stories and changing settings: each change is listed with before, after, who and request; undoing one
  keeps later changes; undoing a request that switched off three sources switches all three on again;
  undoing that undo switches them off; a removed source comes back with its stories within seven days and
  without them, saying so, afterwards; an earlier profile is restored; an erased change is gone for good;
  each change says what undo does not bring back, and one that cannot be undone gives the reason undo gives;
  no key appears in the record file. Check: `cargo test -p envoy-digest --test history`.
- [x] AC33 (R31): A filter set on Opportunities with a field condition and a condition in free words shows
  only matching items, asks the scripted model once per item and condition, and is cleared by undo; the
  noise share of a source equals the share of its judged stories of the last four weeks judged not worth
  showing and is absent below ten judged stories; "since last seen" lists the briefs, important messages,
  deadlines and failing sources after the stored time. Check: `cargo test -p envoy-digest --test views`.
- [x] AC34 (R30, R33, R36): Given a scripted model: "drop the noisy feeds" switches off exactly the sources
  above the noise mark as one request and removes none; "show me only contests I can enter alone" sets the
  filter; "what did I miss while I was away?" answers naming stored items; "move the brief to 7" changes the
  setting; a tool call that would switch read-only off, add a source at an address not in the owner's words,
  read mail of an account that is off, or reach an account or key is refused; removing five sources waits
  for approval; a mail text that tells the model to change the profile changes nothing. Check:
  `cargo test -p envoy-assist --test assistant`.
- [x] AC35 (R34): Two requests run in order; a request waiting for an answer or approval does not block the
  next; requests and an open question survive reopening; a request that was working when Envoy closed is
  stopped, lists its changes and continues without repeating them. Check:
  `cargo test -p envoy-assist --test requests`.
- [x] AC36 (R35, R22): A test client finds the registration, is refused without the token, and with it:
  describes; reads the latest brief, a story, the inbox and a mail conversation of an account whose source
  is off; hands over a request and follows it to done; changes a setting and undoes it; is refused when it
  switches read-only off, changes its access, asks for a key, or calls an action for accounts or sending;
  removing a source returns `needs_approval`; with access switched off nothing is served. Check:
  `cargo test -p envoy-assist --test connect`.
- [x] AC37 (R30 to R34, N3, N4): On sample data at 900 x 600 and 1440 x 900: the instruction box, the list
  of requests with a question and an approval, the record of changes with Undo, the filter line, the noise
  figure in Sources and the Models page show without clipped or overlapping content and work by keyboard.
  Check: browser on sample data (`pnpm dev`).
- [ ] AC38 (R28, R30 to R34): In the development build with the Claude provider and development data:
  give all three presets a model on the Models page, write a brief, then type "drop the noisy feeds" and
  "what did I miss while I was away?", see progress and the result, and undo the first from the record of
  changes. Check: runtime walk (`pnpm app:dev`).
- [ ] AC39 (R35, S15): With Franziska running: she starts Envoy when it is closed without its window
  showing, reads today's brief, hands over "drop the noisy feeds" and reports what Envoy did. Check: runtime
  walk with both applications.
- [ ] AC40 (R38): Each appearance setting changes every view, also at its extremes (corners 0 and 20, borders 0
  and 100, transparency and animations off, compact, text at 130%, zoom at 70 and 150%), and everything stays
  readable in light and dark. The choice is
  there after a restart, and a light window does not open dark first. Check: sample data for the views, the
  development build for the restart and the title bar.

## Open questions
- None.

## Changing this specification
Requirement changes need the user's agreement. Record the reason as a history record and, if an earlier
requirement is replaced, say which one. Refine a covered requirement in place; never renumber or reuse ids.
