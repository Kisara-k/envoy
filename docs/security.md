# Security

Needed because the app holds credentials for the owner's mail accounts and paid services, shows content
written by strangers, gives collected text to a language model, and fetches web pages. Reviewed
2026-12-15 at version 0.1.0.

## What could go wrong
- A refresh token leaks: whoever has it (with the OAuth client) can read and change that account's mail.
- A hostile message runs code in the window, reaches the commands, or makes the app open something
  dangerous.
- A message reports back to its sender that it was opened.
- Another local program interferes with sign-in.
- Private mail is sent to the model provider without the owner having chosen that.
- Text in a story or a message, written for the model, makes Envoy do or show something the owner did not
  ask for (prompt injection): a planted link, a fetched address, a false deadline.
- A link in a feed or a message makes Envoy request an address inside the owner's network.
- A key for a paid service leaks, or a fault spends money without bound.

## What is in place
| Area | Protection | Enforced by | Status |
|---|---|---|---|
| Credentials at rest | Refresh tokens and the OAuth client only in Windows Credential Manager; access tokens only in memory | `crates/mail/src/vault.rs`, `auth.rs` | verified: `cargo test -p envoy-mail --test accounts` scans the data folder for tokens |
| Permission | One scope, `gmail.modify`: no permanent deletion, no settings or filters | `GMAIL_SCOPE` in `crates/mail/src/model.rs` | verified in the same test |
| Sign-in | PKCE (S256), random `state`, loopback listener on `127.0.0.1` at a random port; requests without the right `state` are ignored; five-minute limit | `auth.rs` | verified: `a_request_with_the_wrong_state_does_not_end_sign_in` |
| Message HTML | Sanitized to an allow list (no scripts, handlers, forms, frames, `<style>`); only `http`, `https`, `mailto` URLs | `crates/mail/src/sanitize.rs` | verified: `cargo test -p envoy-mail sanitize` |
| Message display | Shown in an `iframe` with `sandbox="allow-same-origin"` (no scripts), with its own policy `default-src 'none'` | `src/app/Reader.tsx` (`HtmlBody`) | verified in a browser on sample data; not yet inspected in the packaged window |
| Remote content | Image sources and CSS `url()` removed until the owner chooses Show images for that conversation | `sanitize.rs`, `Reader.tsx` | verified by test and in a browser |
| Links | Opened by the shell in the system browser, and only `http`, `https` or `mailto` | `open_link` in `src-tauri/src/commands.rs` | verified: `cargo test -p envoy` |
| Window | Content security policy without inline or remote scripts; the front end has no Tauri permissions beyond `core:default` | `src-tauri/tauri.conf.json`, `capabilities/default.json` | reported |
| Keys | The Anthropic key, X token and Reddit client only in Windows Credential Manager; never returned to the window once stored | `DigestService::set_key`, `key_status` | verified: `cargo test -p envoy-digest --test judge` scans the data folder for keys |
| Mail and the model | Mail is collected for the brief only from accounts whose source the owner switched on (off by default); switching it off deletes what was collected; mail text is cleared after seven days | `crates/digest/src/service.rs`, `store.rs` | verified: `cargo test -p envoy-digest --test mail` |
| What the model can do | No tools. It returns JSON naming stories by id; unknown ids are dropped, section limits are enforced, every link comes from the stored item, and web and mail addresses are removed from its words | `judge.rs`, `brief.rs` | verified: `--test judge`, `--test brief` |
| Model-stated facts | An opportunity's deadline counts as read on its page only when the words the model quotes are found in the fetched page | `brief.rs` | verified: `--test brief` |
| Fetching pages | Only `http`/`https`, at most 2 MB and 20 s, at most three redirects, and never a loopback, private or link-local host (also after a redirect). Pages are fetched for shortlisted public stories only, never for an item that came from mail | `crates/digest/src/text.rs`, `service.rs` | verified: unit test in `text`, and `--test mail` (a link in a message is not requested) |
| Collected text | Shown as plain text everywhere; never rendered as HTML | front end | reported |
| Spending | Stories judged per day and X posts read per day are capped (Settings); a brief that fails is retried twice, then waits for the owner; each brief states tokens and estimated cost | `service.rs`, `schedule.rs` | verified: `--test judge`, `--test collect`, `cargo test -p envoy-digest schedule` |
| Removed accounts | Credential deleted, Google asked to revoke it, cached rows deleted with `secure_delete` | `service.rs`, `store.rs` | verified by test |

## Data flows and external services
- Google: `accounts.google.com` (sign-in page in the browser), `oauth2.googleapis.com` (tokens),
  `gmail.googleapis.com` (mail). With Show images, the message's own image hosts are contacted.
- Sources the owner added: each feed or page address, `hn.algolia.com`, `devpost.com`, and with the
  owner's keys `oauth.reddit.com` and `api.x.com`. They receive ordinary requests with the user agent
  `envoy-digest`, and nothing about the owner.
- The pages of stories shortlisted for a brief (at most 20 a day), fetched the same way.
- Anthropic (`api.anthropic.com`), with the owner's key: the interest profile, titles of up to 20 stories
  the owner marked, and for each story being judged its title, source name and up to 700 characters of
  text. For mail accounts switched on, that includes sender, subject and up to 1,500 characters of recent
  inbox messages. Anthropic's retention terms for API data apply. Nothing else leaves the computer.
- Stored locally in `%LOCALAPPDATA%\Envoy\envoy.db`, unencrypted: sources, collected stories with up to
  4,000 characters of text, verdicts, briefs, settings including the interest profile.
- Stored locally in `%LOCALAPPDATA%\Envoy\mail.db`: account addresses, and a cache of list rows
  and opened conversations, including message bodies, unencrypted. It is rebuilt from Gmail on demand
  and removed per account when the account is removed.

## Permissions requested and why
`https://www.googleapis.com/auth/gmail.modify`: read mail, change labels (read state, star, archive), move
to the bin, and (not used yet) send. Google classes it as restricted; an app used only by its owner does
not need Google's verification.

## How to re-check
- `pnpm verify` (all tests above).
- Search the data folder for a token: none of the files may contain the refresh token shown in
  Credential Manager under `envoy`.
- In the running window, open a message with images: no request leaves until Show images is chosen
  (WebView2 developer tools, Network).

## Known and accepted risks
- The mail cache is not encrypted; it relies on the Windows account. Accepted for a single-user machine
  (proposed 2026-12-10, not yet confirmed by the owner).
- The OAuth client secret of a desktop client is not confidential by Google's own description.
- `sandbox="allow-same-origin"` lets the window read the frame to size it and catch link clicks; safety
  rests on scripts being both removed and not allowed to run.
- Prompt injection cannot be ruled out: a story can still talk the model into misjudging it or describing
  it wrongly. What it cannot do is add a link, make Envoy fetch an address, or act on mail.
- The private-address check looks at the host as written; a public name that resolves to a private
  address is not caught. Accepted: such a request would only be a GET whose answer is shown to the owner.
- Titles and text of public stories, and mail from accounts switched on, go to Anthropic. That is the
  purpose of the app and is the owner's choice per mail account.
- The debug build can be pointed at other endpoints only by changing code; there is no runtime switch.
