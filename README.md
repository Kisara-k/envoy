# envoy

A personal digest for someone who does not follow feeds. Envoy reads the sources you choose (feeds, Hacker
News, Devpost, pages you watch, Reddit, X, and the Gmail accounts you switch on), has a model you choose
judge every story against a description of what you care about, and writes one short brief a day: what is worth
knowing, what you could take part in, and which mail needs you. The mail window is still there for
acting on what the brief surfaces.

## Quick start

Prerequisites: Windows 11, Rust 1.100 or newer, Node 26 with pnpm 12, and the WebView2 runtime (part of
Windows 11).

```powershell
pnpm install
pnpm app:dev
```

`pnpm app:dev` opens the window with its own development data. `pnpm dev` serves only the front end on
sample data at http://localhost:1440 (add `?empty` or `?trouble` for the first-run and error states).
`pnpm app:build` produces `target\release\envoy.exe`.
`pnpm demo` makes pictures and videos of how Envoy is used in `demo/` (git-ignored); see `scripts/demo.mjs`.

## First brief

1. In **Settings**, under Models, give the presets Quick, Standard and Deep a model. The providers are:
   - **Claude**: Envoy runs Claude Code on this computer, signed in with your Claude subscription. Install
     [Claude Code](https://code.claude.com/docs/en/setup), run `claude` once in a terminal and sign in.
     No key is stored; requests count against your plan's limits.
   - **OpenRouter**: needs a key, kept in Windows Credential Manager and billed by OpenRouter.
   - **Ollama**: models on this computer; nothing you send leaves it.

   Presets are shared with your other applications. Judging uses Quick, the brief Deep and the Assistant
   Standard; the page shows what each task runs on and lets you change it. The limits in Settings bound
   how many stories a day are judged.
2. In **Settings**, describe what you care about in a few lines. This decides what reaches you.
3. In **Sources**, add the suggested sources, then your own: any RSS or Atom feed, a page to watch for
   new text (an events or announcements page), Hacker News or Devpost searches.
4. On **Today**, choose **Write today's brief**. After that Envoy writes one each day at the time set in
   Settings, as long as it is running; closing the window leaves it in the notification area.

Mark stories with save, more like this, less like this or dismiss: the marks are shown to the model as
examples the next time it judges.

Optional sources that need your own keys:
- **Reddit**: an API client of type script from https://www.reddit.com/prefs/apps, stored in Settings as
  `client-id:client-secret`. Reddit refuses anonymous reading. Not yet tried against the real service.
- **X**: a bearer token from https://developer.x.com/. X charges per post read; the daily limit in
  Settings bounds it. Not yet tried against the real service.
- **Mail**: connect Gmail (below), then switch the account on under Sources. Only then is its recent
  inbox mail sent to the model.

The same operations work without the window:

```powershell
cargo run --release -p envoy-cli -- help
```

## Tell Envoy what to do

The box at the top of every view takes an instruction or a question: "drop the noisy feeds", "what did I
miss while I was away?", "move the brief to 7". Envoy's Assistant carries it out. The **Assistant** view
lists each request and every change, yours included. Undo takes a change back, and a change says when it
cannot be undone or what does not come back. The Assistant asks first before erasing a recorded change,
removing more than three sources at once or switching off a mail or WhatsApp source, unless your words asked
for exactly that. It cannot send anything, change Gmail or WhatsApp, or reach accounts or keys.
While its switch in Settings is on (it is on at first), a connected agent on this computer can read
everything here, mail and chats included; see [docs/security.md](docs/security.md).

## Read-only mode

Envoy starts in **read-only mode**: it only reads. It does not mark mail as read, star, archive or delete
it, and it does not send WhatsApp messages. The mail and WhatsApp parts of Envoy refuse those changes
themselves, so the window cannot make them by mistake. Turn it off in **Settings**, under Safety, when you
want Envoy to act on mail or to reply.

## WhatsApp

Envoy can join your own WhatsApp account as a linked device, keep the text of messages that arrive from
then on, and tell you which chats need you.

**Read this first.** WhatsApp has no official way to read a personal account. Envoy uses an unofficial
client ([whatsapp-rust](https://github.com/oxidezap/whatsapp-rust)), which WhatsApp's terms do not
allow, and WhatsApp can restrict or ban an account for it. Envoy does not show you as online, sends no
read receipts, loads no older messages, and sends only replies you type, but none of that makes it safe.

1. In **Inbox**, choose **Link WhatsApp**, confirm, and scan the code with your phone (WhatsApp, Settings,
   Linked devices, Link a device).
2. Switch **WhatsApp** on in the same place. Only then are chats sent to the model for judging: direct chats,
   and group chats if you tick Groups.
3. Chats and mail that need you show as **Important**, with the reason. Flag a row to overrule the verdict;
   your marks become examples. Open a chat to read it and reply.

Envoy must be running to receive messages (it stays in the notification area). **Unlink** removes the
device from your account and deletes every stored message. Linking was reached on this computer up to the
code; receiving and replying have not been tried with a real account yet.

## Connect Gmail

Envoy signs in through a Google Cloud project that belongs to you. This is done once and serves all
your accounts. Nothing in it costs money.

1. Open https://console.cloud.google.com/ and create a project (any name).
2. In **APIs & Services > Library**, find **Gmail API** and enable it.
3. Open **Google Auth Platform** and choose **Get started**. Enter an app name (for example Envoy) and
   your email address. For **Audience** choose **External**. Finish the form.
4. In **Data Access**, choose **Add or remove scopes** and add
   `https://www.googleapis.com/auth/gmail.modify`. Save.
5. In **Audience**, choose **Publish app**. Without this the project stays in testing, where sign-ins
   expire after seven days and each account has to be listed as a test user. Google does not need to
   verify an app that only you use.
6. In **Clients**, choose **Create client**, type **Desktop app**. Download the JSON when it is offered;
   the secret cannot be shown again later.
7. In Envoy, choose **Accounts**, paste the contents of that JSON file and save. Then choose **Add
   account** once for each Gmail account and sign in in the browser.

At sign-in Google shows a "Google hasn't verified this app" screen, because the project is your own:
choose **Advanced**, then **Go to Envoy**, and leave the permission to read and manage mail ticked.

What is kept where, and what Envoy can and cannot do with your mail, is described in
[docs/security.md](docs/security.md).

## Documentation

The [user guide](docs/guide/README.md) shows each view and everyday tasks.

For development, start at [docs/README.md](docs/README.md): specification, architecture, plan and current status,
development history. Development commands (lint, tests, verify) are in [AGENTS.md](AGENTS.md).
