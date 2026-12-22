# The window, view by view

[User guide](README.md) > The window

Every view is reached from the bar along the top. Below 1100 px wide, only the current view keeps
its label; the others show an icon that names itself when you point at it.

## First start

![Today on first start, with the three setup steps](images/01-first-run.png)

Until Envoy is set up, **Today** shows **Finish setting up** with three steps, each with a button
that takes you to the right place:

1. **Choose how Envoy reaches a model** (Open Settings): your Claude plan through Claude Code,
   OpenRouter, a local Ollama, or an Anthropic API key.
2. **Describe what you care about** (Write profile): a few lines in your own words.
3. **Choose your sources** (Open Sources): start from the suggested list, then add your own.

The card disappears once all three are done, and **Write today's brief** becomes available.

## Today

![Today's brief](images/02-today.png)

The brief for the day, written by the model from what scored well.

- **Heading**: the date and a one-line summary of the day. **Rebuild** writes it again;
  the copy button next to it copies the brief as Markdown.
- **Sections**: **Worth knowing**, **Opportunities** and **Messages that need you**, each with a
  count. A section with nothing in it is left out, and a quiet day can leave the whole brief empty.
- **Each story**: the title opens the original. Below it, one or two sentences, a **Why** line saying
  why it reached you, the source, and signals such as points and comments or "Also in 2 other
  sources".
- **Marks** at the top right of every story: **Save**, **More like this**, **Less like this** and
  **Dismiss**. Envoy shows your marks to the model as examples the next time it judges. Stories from
  a discussion site also have **Open the discussion**.
- **Side column**: **Deadlines this week** (opens Opportunities), **Collection** (when sources were
  last read, how many stories were new and judged, what this brief cost, and **Collect now**), and
  **Earlier briefs**. If a source could not be read, a red line here takes you to Sources.

## Inbox

![Inbox with the reading-from list and an open WhatsApp chat](images/04-inbox-chat.png)

Mail and WhatsApp chats, each with Envoy's verdict on whether it needs you.

- **Reading from**: one switch per Gmail account and one for WhatsApp. Nothing from an account is sent
  to the model until its switch is on; an account that is off says "Off: nothing is sent to Claude".
  WhatsApp also has **Groups** (judge group chats too) and **Unlink**.
- **Important** and **Everything** tabs.
- **Each row**: who or what it is, how long ago, a summary, **Important** or **Not important**, and
  Envoy's reason. The flag at the right overrules the verdict; your flags become examples for the
  model. Open a row to read it: mail shows the sender, an excerpt and **Open in Gmail**; a chat shows
  its messages.
- **Reply** (WhatsApp only): a text box and **Send**, sent exactly as typed. With read-only mode on, a
  note takes its place.
- **Check now** reads mail and chats again.

### Linking WhatsApp

![The risk warning shown before linking WhatsApp](images/11-whatsapp-warning.png)

**Link WhatsApp** first explains that Envoy uses an unofficial client and that WhatsApp can restrict
or ban an account for it. Tick **I understand the risk to my account** to continue.

![The code to scan from the phone](images/12-whatsapp-code.png)

**Show the code to scan** shows a code; on your phone open WhatsApp, Settings, Linked devices, Link a
device, and point the phone at it. The card closes once the phone has linked. Read the
[WhatsApp section of the README](../../README.md#whatsapp) before you do this.

## Opportunities

![Opportunities with deadlines and decisions](images/05-opportunities.png)

Contests, hackathons, grants and calls that Envoy judged worth your time, soonest deadline first.

- **Tabs**: **Open** (including the ones you are interested in), **Interested**, **Applied**, and
  **Passed or dismissed**. An opportunity whose deadline has passed moves to the last tab.
- **Your decision**: **Interested**, **Applied** or **Not for me** on each card.
- **Facts**: deadline (amber within a week), who it is open to, where, team size, prize, cost and
  organiser. The deadline says **Read on its page** when Envoy found it on the opportunity's own page,
  or **Not confirmed** when it did not.

## Library

![Library with search, source filter and lanes](images/06-library.png)

Everything Envoy collected, with what it made of each story.

- **Search stories** (press Enter) and a filter by source.
- **Tabs**: **Relevant**, **Knowledge**, **Opportunities**, **Mail**, **Saved** and **Everything**.
- **Each story**: summary, source, lane (Knowledge, Opportunity, Mail, or **Set aside** with the
  reason), score and date, with the same marks as on Today. **Show more** loads the next 40.

## Mail

![Mail with accounts, folders, the list and an open conversation](images/07-mail.png)

A full mail window for the Gmail accounts you connected, whether or not Envoy judges them.

- **Left**: **All accounts** or one account (each has its own colour), then the folders (Inbox,
  Starred, Sent, Drafts, All mail, Spam, Bin) and the account's labels.
- **Middle**: conversations, unread ones with a dot. Point at a row for star, read state, archive and
  bin. **Show older** loads more.
- **Right**: the open conversation. Images are hidden until you choose **Show images**, so the sender
  cannot tell you opened it. With read-only mode on, a **Read-only** tag replaces the tools.
- **Top bar**: **Search mail**, check for new mail, and **Accounts**.
- **Keys**: `/` search, arrow keys move through the list, `Esc` closes the conversation, and with
  read-only mode off `E` archive, `Delete` bin, `S` star, `U` read or unread.

Mail can be read here but not answered; reply in Gmail.

### Accounts

![The Accounts dialog](images/08-accounts.png)

Opened from **Accounts** in Mail or **Manage accounts** in Settings. **Google access** holds the
sign-in client from your own Google Cloud project (set up once, see
[Connect Gmail](../../README.md#connect-gmail)); **Gmail accounts** lists each account with
**Remove**, and **Add account** signs in another in your browser.

## Sources

![Sources with the list, the add form and mail and WhatsApp](images/09-sources.png)

Where Envoy looks. Each source is read on its own schedule and fails on its own.

- **Suggested sources**: **Add all** adds the suggestions you do not have yet.
- **Each source**: a switch, its name and when it was last read (in red with the reason if it
  failed), its kind, how often it is read, how many stories it brought, and remove.
- **Add a source**: choose the kind (Feed, Web page, Hacker News, Devpost, Reddit, X), give the
  address or search, optionally a name, and tick **Lists opportunities** for pages of contests or
  calls. **Try it** shows what it would bring before you add it. Reddit and X need your own keys in
  Settings, and X charges per post read.
- **Mail and WhatsApp**: the same switches as in Inbox, with how often each is read.

## Settings

![Settings](images/10-settings.png)

Opened from the cog at the top right. The form is saved as a whole with **Save settings** at the
bottom; **Discard** drops your changes.

- **Safety**: **Read-only mode**. On, Envoy does not mark mail read, star, archive, delete, or send
  WhatsApp messages.
- **What you care about**: what you work on, what you want to hear about and what you do not. This
  decides what reaches you.
- **Schedule and limits**: when the brief is written, how often sources are checked, how many
  stories may be judged a day, how many X posts may be read, and how long stories are kept.
- **Model**: **Claude plan**, **OpenRouter or Ollama**, or **Anthropic API key**, and the model names
  for judging (small and cheap, runs on every story) and for writing the brief (one request a day).
- **Running**: keep running in the notification area when the window closes, start with Windows, and
  a notification when the brief is ready.
- **Keys**: stored one at a time in Windows Credential Manager when you choose **Store**, and never
  shown again.
- **Mail accounts**: **Manage accounts** opens the Accounts dialog.
