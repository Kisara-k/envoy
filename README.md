# mailroom

Desktop mail client for viewing and managing several Gmail accounts in one place.

## Quick start

Prerequisites: Windows 11, Rust 1.100 or newer, Node 26 with pnpm 12, and the WebView2 runtime (part of
Windows 11).

```powershell
pnpm install
pnpm app:dev
```

`pnpm app:dev` opens the window with its own development data. `pnpm dev` serves only the front end on
sample data at http://localhost:1440 (add `?empty` or `?trouble` for the first-run and error states).
`pnpm app:build` produces `target\release\mailroom.exe`.

## Connect Gmail

Mailroom signs in through a Google Cloud project that belongs to you. This is done once and serves all
your accounts. Nothing in it costs money.

1. Open https://console.cloud.google.com/ and create a project (any name).
2. In **APIs & Services > Library**, find **Gmail API** and enable it.
3. Open **Google Auth Platform** and choose **Get started**. Enter an app name (for example Mailroom) and
   your email address. For **Audience** choose **External**. Finish the form.
4. In **Data Access**, choose **Add or remove scopes** and add
   `https://www.googleapis.com/auth/gmail.modify`. Save.
5. In **Audience**, choose **Publish app**. Without this the project stays in testing, where sign-ins
   expire after seven days and each account has to be listed as a test user. Google does not need to
   verify an app that only you use.
6. In **Clients**, choose **Create client**, type **Desktop app**. Download the JSON when it is offered;
   the secret cannot be shown again later.
7. In Mailroom, choose **Accounts**, paste the contents of that JSON file and save. Then choose **Add
   account** once for each Gmail account and sign in in the browser.

At sign-in Google shows a "Google hasn't verified this app" screen, because the project is your own:
choose **Advanced**, then **Go to Mailroom**, and leave the permission to read and manage mail ticked.

What is kept where, and what Mailroom can and cannot do with your mail, is described in
[docs/security.md](docs/security.md).

## Documentation

Start at [docs/README.md](docs/README.md): specification, architecture, plan and current status,
development history. Development commands (lint, tests, verify) are in [AGENTS.md](AGENTS.md).
