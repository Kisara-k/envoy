# Security

Needed because the app holds credentials for the owner's mail accounts, shows content written by
strangers, and calls an external service. Reviewed 2026-12-10 at version 0.1.0.

## What could go wrong
- A refresh token leaks: whoever has it (with the OAuth client) can read and change that account's mail.
- A hostile message runs code in the window, reaches the commands, or makes the app open something
  dangerous.
- A message reports back to its sender that it was opened.
- Another local program interferes with sign-in.

## What is in place
| Area | Protection | Enforced by | Status |
|---|---|---|---|
| Credentials at rest | Refresh tokens and the OAuth client only in Windows Credential Manager; access tokens only in memory | `crates/core/src/vault.rs`, `auth.rs` | verified: `cargo test -p mailroom-core --test accounts` scans the data folder for tokens |
| Permission | One scope, `gmail.modify`: no permanent deletion, no settings or filters | `GMAIL_SCOPE` in `crates/core/src/model.rs` | verified in the same test |
| Sign-in | PKCE (S256), random `state`, loopback listener on `127.0.0.1` at a random port; requests without the right `state` are ignored; five-minute limit | `auth.rs` | verified: `a_request_with_the_wrong_state_does_not_end_sign_in` |
| Message HTML | Sanitized to an allow list (no scripts, handlers, forms, frames, `<style>`); only `http`, `https`, `mailto` URLs | `crates/core/src/sanitize.rs` | verified: `cargo test -p mailroom-core sanitize` |
| Message display | Shown in an `iframe` with `sandbox="allow-same-origin"` (no scripts), with its own policy `default-src 'none'` | `src/app/Reader.tsx` (`HtmlBody`) | verified in a browser on sample data; not yet inspected in the packaged window |
| Remote content | Image sources and CSS `url()` removed until the owner chooses Show images for that conversation | `sanitize.rs`, `Reader.tsx` | verified by test and in a browser |
| Links | Opened by the shell in the system browser, and only `http`, `https` or `mailto` | `open_link` in `src-tauri/src/commands.rs` | verified: `cargo test -p mailroom` |
| Window | Content security policy without inline or remote scripts; the front end has no Tauri permissions beyond `core:default` | `src-tauri/tauri.conf.json`, `capabilities/default.json` | reported |
| Removed accounts | Credential deleted, Google asked to revoke it, cached rows deleted with `secure_delete` | `service.rs`, `store.rs` | verified by test |

## Data flows and external services
- Google only: `accounts.google.com` (sign-in page in the browser), `oauth2.googleapis.com` (tokens),
  `gmail.googleapis.com` (mail). Nothing is sent anywhere else. With Show images, the message's own image
  hosts are contacted.
- Stored locally in `%LOCALAPPDATA%\Mailroom\mailroom.db`: account addresses, and a cache of list rows
  and opened conversations, including message bodies, unencrypted. It is rebuilt from Gmail on demand
  and removed per account when the account is removed.

## Permissions requested and why
`https://www.googleapis.com/auth/gmail.modify`: read mail, change labels (read state, star, archive), move
to the bin, and (not used yet) send. Google classes it as restricted; an app used only by its owner does
not need Google's verification.

## How to re-check
- `pnpm verify` (all tests above).
- Search the data folder for a token: none of the files may contain the refresh token shown in
  Credential Manager under `mailroom`.
- In the running window, open a message with images: no request leaves until Show images is chosen
  (WebView2 developer tools, Network).

## Known and accepted risks
- The mail cache is not encrypted; it relies on the Windows account. Accepted for a single-user machine
  (proposed 2026-12-10, not yet confirmed by the owner).
- The OAuth client secret of a desktop client is not confidential by Google's own description.
- `sandbox="allow-same-origin"` lets the window read the frame to size it and catch link clicks; safety
  rests on scripts being both removed and not allowed to run.
- The debug build can be pointed at other endpoints only by changing code; there is no runtime switch.
