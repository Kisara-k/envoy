# Security

Needed because the app holds credentials for the owner's mail accounts and paid services, shows content
written by strangers, gives collected text to a language model, and fetches web pages. Reviewed
2026-12-15 and 2026-12-22 at version 0.1.0.

## What could go wrong
- A refresh token leaks: whoever has it (with the OAuth client) can read and change that account's mail.
- A hostile message runs code in the window, reaches the commands, or makes the app open something
  dangerous.
- A message reports back to its sender that it was opened.
- Another local program interferes with sign-in.
- Private mail is sent to the model provider without the owner having chosen that.
- Text in a story or a message, written for the model, makes Envoy do or show something the owner did not
  ask for (prompt injection): a planted link, a fetched address, a false deadline, or, through the
  Assistant, a change to sources or settings.
- Another program on this computer uses the connection Envoy serves to read mail and chats.
- A link in a feed or a message makes Envoy request an address inside the owner's network.
- A key for a paid service leaks, or a fault spends money without bound.
- WhatsApp restricts or bans the owner's account because Envoy is an unofficial client.
- Envoy sends a WhatsApp message the owner did not write, or shows the owner as online or as having read
  a message.
- Envoy changes the owner's mail or sends a WhatsApp message while the owner wants it only to read.
- The WhatsApp session keys are copied from the data folder: whoever has them can act as a linked device
  of the account until the owner removes that device on the phone.

## What is in place
| Area | Protection | Enforced by | Status |
|---|---|---|---|
| Credentials at rest | Refresh tokens and the OAuth client only in Windows Credential Manager; access tokens only in memory | `crates/mail/src/vault.rs`, `auth.rs` | verified: `cargo test -p envoy-mail --test accounts` scans the data folder for tokens |
| Read-only mode | A setting, on by default and for older settings. While on, `MailService::modify_thread` and `Link::send_text` refuse before any request leaves; both start read-only and the shell opens them up only from the saved setting (at start and on save). The window also skips mark-read on open, hides mail actions, their keys and the reply box | `crates/mail/src/service.rs`, `crates/whatsapp/src/link.rs`, `src-tauri/src/lib.rs`, `digest_commands.rs::save_settings`, `src/core/store.ts` | verified: `cargo test -p envoy-mail --test actions`, `cargo test -p envoy-whatsapp --features link --test link`, `pnpm test` |
| Permission | One scope, `gmail.modify`: no permanent deletion, no settings or filters | `GMAIL_SCOPE` in `crates/mail/src/model.rs` | verified in the same test |
| Sign-in | PKCE (S256), random `state`, loopback listener on `127.0.0.1` at a random port; requests without the right `state` are ignored; five-minute limit | `auth.rs` | verified: `a_request_with_the_wrong_state_does_not_end_sign_in` |
| Message HTML | Sanitized to an allow list (no scripts, handlers, forms, frames, `<style>`); only `http`, `https`, `mailto` URLs | `crates/mail/src/sanitize.rs` | verified: `cargo test -p envoy-mail sanitize` |
| Message display | Shown in an `iframe` with `sandbox="allow-same-origin"` (no scripts), with its own policy `default-src 'none'` | `src/app/Reader.tsx` (`HtmlBody`) | verified in a browser on sample data; not yet inspected in the packaged window |
| Remote content | Image sources and CSS `url()` removed until the owner chooses Show images for that conversation | `sanitize.rs`, `Reader.tsx` | verified by test and in a browser |
| Links | Opened by the shell in the system browser, and only `http`, `https` or `mailto` | `open_link` in `src-tauri/src/commands.rs` | verified: `cargo test -p envoy` |
| Window | Content security policy without inline or remote scripts; the front end has no Tauri permissions beyond `core:default` | `src-tauri/tauri.conf.json`, `capabilities/default.json` | reported |
| Keys | The X token and Reddit client, and the model providers' keys (service `agentic-models`, kept by the shared library), only in Windows Credential Manager; never returned to the window once stored | `DigestService::set_key`, `key_status`, `agent-kit` | verified: `cargo test -p envoy-digest --test judge` scans the data folder for keys |
| Mail and the model | Mail is collected for the brief only from accounts whose source the owner switched on (off by default); switching it off deletes what was collected; mail text is cleared after seven days. The limit is on Envoy's models only, not on the connection for agents | `crates/digest/src/service.rs`, `store.rs` | verified: `cargo test -p envoy-digest --test mail` |
| What the pipeline's model can do | No tools. It returns JSON naming stories by id; unknown ids are dropped, section limits are enforced, every link comes from the stored item, and web and mail addresses are removed from its words | `judge.rs`, `brief.rs` | verified: `--test judge`, `--test brief` |
| What the Assistant can do | Tools only over `DigestService` and the record of changes: sources, settings, marks, importance, status, filters, runs, undo, erase, reading stored items. No tool for accounts, keys, the WhatsApp link, Gmail or sending. Decided in code: approval before erasing a recorded change, removing more than three sources in a request or switching off a mail or WhatsApp source (unless the owner's words ask for exactly that); read-only cannot be switched off; a source address must be in the owner's words or the starter list; mail and chat text only from sources switched on; the profile is not rewritten in a request that read messages unless the owner spoke of interests; a link of the model's own making loses its scheme | `crates/assist/src/{tools,guard}.rs` | verified: `cargo test -p envoy-assist --test assistant` |
| Record of changes | Every change by the owner, the Assistant or a connected agent is recorded before it is written and can be erased for good; each entry says how far it can be undone; keys are never recorded | `crates/digest/src/{changes,history}.rs` | verified: `cargo test -p envoy-digest --test history` |
| Connection for agents | Served on 127.0.0.1 only while the owner's switch is on, behind a token in the registration file; no function for accounts, keys, the WhatsApp link, Gmail changes or sending; read-only cannot be switched off and its access cannot be changed through it; destructive actions wait for the owner's approval in Envoy; with the switch off the registration is removed; what passes is not logged | `crates/assist/src/link.rs`, `agent-kit` `connect` | verified: `cargo test -p envoy-assist --test connect`; not observed with Franziska |
| Model-stated facts | An opportunity's deadline counts as read on its page only when the words the model quotes are found in the fetched page | `brief.rs` | verified: `--test brief` |
| Fetching pages | Only `http`/`https`, at most 2 MB and 20 s, at most three redirects, and never a loopback, private or link-local host (also after a redirect). Pages are fetched for shortlisted public stories only, never for an item that came from mail | `crates/digest/src/text.rs`, `service.rs` | verified: unit test in `text`, and `--test mail` (a link in a message is not requested) |
| Collected text | Shown as plain text everywhere; never rendered as HTML | front end | reported |
| Spending | Stories judged per day and X posts read per day are capped (Settings); a brief that fails is retried twice, then waits for the owner; each brief states the tokens used; no money amount is estimated or bounded | `service.rs`, `schedule.rs` | verified: `--test judge`, `--test collect`, `cargo test -p envoy-digest schedule` |
| WhatsApp link | Starts only after the owner confirms the stated risk; presence is never announced (`PresencePolicy::Manual`), no read receipt is sent, no history or media is downloaded | `crates/whatsapp/src/link.rs`, `src/app/digest/Inbox.tsx` | reported: read from the client library's documentation and code, not observed with a real account |
| WhatsApp sending | One operation, `Link::send_text`, reached only from the reply box; it takes the owner's text and a chat Envoy already has messages from. The model, the schedule and the digest library have no path to it | `link.rs`, `whatsapp_commands.rs` | verified by reading: `envoy-digest` builds without the `link` feature |
| WhatsApp and the model | Chats are collected for judging only when the owner switched the source on, direct chats only unless groups are switched on; switching off deletes what was collected; links inside messages are never fetched | `crates/digest/src/sources/whatsapp.rs`, `service.rs` | verified: `cargo test -p envoy-digest --test messages` |
| Unlinking | Removes the device from the account, deletes the session files and every stored message, and removes the source with what was collected | `Link::unlink`, `Store::clear` | verified in part: `cargo test -p envoy-whatsapp --features link --test link -- --ignored` (session file gone), `--test messages` (source and items gone) |
| Notifications | Name who wrote, never what | `tell` in `src-tauri/src/lib.rs` | reported |
| Claude plan | Envoy never sees or stores the plan's sign-in: the shared library starts the installed Claude Code program, which holds its own credentials | `agent-kit` models | reported: the library's own documentation and tests |
| Removed accounts | Credential deleted, Google asked to revoke it, cached rows deleted with `secure_delete` | `service.rs`, `store.rs` | verified by test |

## Data flows and external services
- Google: `accounts.google.com` (sign-in page in the browser), `oauth2.googleapis.com` (tokens),
  `gmail.googleapis.com` (mail). With Show images, the message's own image hosts are contacted.
- WhatsApp (`web.whatsapp.com` and its media and signalling hosts), while linked: the traffic of a linked
  device, end-to-end encrypted by the client library. Envoy adds nothing to it but the replies the owner
  sends.
- Sources the owner added: each feed or page address, `hn.algolia.com`, `devpost.com`, and with the
  owner's keys `oauth.reddit.com` and `api.x.com`. They receive ordinary requests with the user agent
  `envoy-digest`, and nothing about the owner.
- The pages of stories shortlisted for a brief (at most 20 a day), fetched the same way.
- The model each task's preset names (Models page): Anthropic through the Claude Code program and the
  owner's plan, OpenRouter with the owner's key, or Ollama on this computer, in which case nothing leaves
  it. The page shows per task where its text goes.
  - Judging and the brief receive: the interest profile, titles of up to 20 stories the owner marked, and
    for each story its title, source name and up to 700 characters of text. For mail accounts switched on,
    sender, subject and up to 1,500 characters of recent inbox messages, and with the WhatsApp source on,
    the name of each chat with news and its latest twelve messages (up to 1,500 characters). The owner's
    importance marks are sent as examples: whether, the subject or chat name, and the sender's name.
  - A free-words filter condition ("can enter alone") is answered by the Judge items model for public
    stories and by the Judge mail and messages model for rows of mail and chats, so filtering the Inbox
    sends their text to that model.
  - The Assistant receives the request and what its tools read: settings with the profile, sources, stored
    items and briefs, mail and chat text of sources switched on.
- A connected agent, when the switch is on: whatever it reads, mail and chats of every connected account and the
  WhatsApp link included, whether or not switched on for Envoy's models. It reaches the model it runs on.
  Reading a mailbox or conversation this way asks Gmail for it.
- The registration file `%APPDATA%\Agentic\apps\envoy.json` (`Agentic.dev`, `envoy.dev.json` for debug
  builds) holds the port and the connection token, readable by any program of the same Windows user.
- Stored locally also: `history.db` (the record of changes, with texts before and after) and `requests.db`
  (requests and their transcripts; stored text a tool read is not kept there, but answers are).
- `%APPDATA%\envoy\appearance.toml` and the shared appearance presets hold colors and sizes only, nothing
  personal. Settings can open their folders in Explorer.
- Stored locally in `%LOCALAPPDATA%\Envoy\envoy.db`, unencrypted: sources, collected stories with up to
  4,000 characters of text, verdicts, briefs, settings including the interest profile.
- Stored locally in `%LOCALAPPDATA%\Envoy\whatsapp.db`, unencrypted: the text of WhatsApp messages
  received since linking (30 days), with chat and sender names. In `whatsapp-session.db`, unencrypted: the
  linked device's identity and encryption keys.
- Stored locally in `%LOCALAPPDATA%\Envoy\mail.db`: account addresses, and a cache of list rows
  and opened conversations, including message bodies, unencrypted. It is rebuilt from Gmail on demand
  and removed per account when the account is removed.

## Permissions requested and why
`https://www.googleapis.com/auth/gmail.modify`: read mail, change labels (read state, star, archive), move
to the bin and out of it, and (not used yet) send. Google lists this scope as enough for each of these requests. Read-only mode keeps Envoy from using anything but reading; Google
still grants the wider permission, so read-only mode is Envoy's own guard, not Google's. Google classes it as restricted; an app used only by its owner does
not need Google's verification.

## How to re-check
- `pnpm verify` (all tests above).
- Search the data folder for a token: none of the files may contain the refresh token shown in
  Credential Manager under `envoy`.
- In the running window, open a message with images: no request leaves until Show images is chosen
  (WebView2 developer tools, Network).

## Known risks
- The mail cache is not encrypted; it relies on the Windows account. Accepted for a single-user machine
  (proposed 2026-12-10, not yet confirmed by the owner).
- The OAuth client secret of a desktop client is not confidential by Google's own description.
- `sandbox="allow-same-origin"` lets the window read the frame to size it and catch link clicks; safety
  rests on scripts being both removed and not allowed to run.
- Using an unofficial WhatsApp client breaks WhatsApp's terms and can cost the account. Not accepted by the
  owner: they suggested WhatsApp integration, and the agent chose this client and built it before telling
  them of the risk (2026-12-15). The window states the risk again and links only after the owner ticks
  that they understand it. Envoy keeps its footprint small (see the
  table) but cannot make it safe.
- The WhatsApp session keys are not in Credential Manager, because the client library keeps them in its
  own SQLite file. They rely on the Windows account, like WhatsApp Desktop's own files. Unlinking, or
  removing the device on the phone, ends what a copy could do.
- With the Claude provider the prompt (profile, story text, message text) passes to another program. Other
  programs of the same Windows user could read it; accepted, as they could read the data folder too
  (the agent's judgment, not confirmed by the owner).
- Anthropic's terms allow a plan's sign-in for ordinary individual use of Claude Code and ask developers
  of products to use API keys. Envoy runs the unmodified program for its one owner. If Envoy were ever
  given to others, they must use their own sign-in or a key, and heavy automated use can hit plan limits.
- Open, not accepted by the owner: prompt injection cannot be ruled out. In the pipeline text can only
  make the model misjudge or misdescribe. The Assistant reads mail and chat text of sources switched on
  and can change sources, interests, marks, filters and settings, so text written for it can cause a wrong
  change without a question; it shows in the record and can be undone as far as its entry says.
- Open, not accepted: the Assistant can add a source, and a collector then requests that address. It must
  appear in the owner's words or the starter list, which does not help against an address the owner pasted
  from an untrusted place.
- Open, not accepted: with a connected agent's access on (the default), mail and chats of every connected account,
  also those never switched on for Envoy's models, are readable through the connection and reach its model.
  Any program running as this Windows user can read the token and do the same.
- Open, not accepted: nothing bounds what models cost in money; Envoy bounds counts and reports tokens.
- The private-address check looks at the host as written; a public name that resolves to a private
  address is not caught. Accepted: such a request would only be a GET whose answer is shown to the owner.
- Titles and text of public stories, and mail from accounts switched on, go to the chosen model. That is the
  purpose of the app and is the owner's choice per mail account.
- The debug build can be pointed at other endpoints only by changing code; there is no runtime switch.
