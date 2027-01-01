---
name: Envoy
description: A dark reading and working tool with tinted glass panels, after the owner's image-translate page.
defaults: # theme-kit.json; the owner can change all of them in Settings
  mode: dark
  accent: "#5fd3a8"
  surface: "#1e3a30"
  panelCorners: 17px
  fieldAndButtonCorners: 10px
  panelAndFieldBorders: 22%
  buttonBorders: 0%
---

# Design

Colors, sizes, corners, borders and motion are the tokens of the shared theme-kit (`--t-...`, `--ui-...`),
worked out from the owner's appearance settings. What only Envoy needs is in `src/design/tokens.css`
(`--app-...`, with light values). No stylesheet of Envoy writes a color, text size, corner or duration
itself. This file records the decisions.

Every gap, padding and margin is a step of `--ui-space-...`, which the Density setting narrows. Still in px: hairlines,
small optical nudges and offsets that follow from an icon's size. Bars and rows have their height in `tokens.css` and
get 4 to 8 px lower in compact. Titles have the kit's roles: a view's name is `page`; the mail list, the open conversation,
an empty state and a dialog are `section`; a part of a dialog, the linking card and a group of changes are `card`; labels over
lists are `group`. Text that is content keeps its own size: the brief's headline, story titles, requests and all mail.

Errors, warnings, success and information have the kit's `--ui-danger`, `--ui-warning`, `--ui-success` and
`--ui-info`, set at the top of `src/theme-kit/ui/tokens.css`. Accounts and kinds of story are only told apart
by colour and have their own values (`--app-tone-...`, `--app-lane-...`).

## Direction
Given by the owner: the glass look of the image-translate page. A deep dark canvas lit by two soft radial
gradients (base tint, accent), panels with a hairline border. Green default: deep green
tint, mint accent. Light mode keeps the same tint and accent on a pale ground. The first values came from that
page's stylesheet, so the direction is the owner's reference, not researched from other mail clients; the
three-pane mail layout itself is the common one. Selected states have an accent fill. Message cards have no border.

## Layout
Top bar: brand, a switch between the views (Today, Inbox, Opportunities, Library, Mail, Sources, Assistant), the state of a
running collection, Settings. Below 1100 px only the current view keeps its label; the others show their
icon with a hover box. Below 720 px, which only a high zoom reaches, the name Envoy goes and the mail search gets its own line.

Today, Inbox, Opportunities, Library, Sources, Assistant and Settings are one scrolling page with a centred glass panel (900
px at most, 760 px for Settings). Today adds a 296 px side column (deadlines this week, collection state,
earlier briefs) that moves below the brief under 1100 px.

The switch is the kit's `.nav-tabs`. Mail adds search, check for mail and Accounts to the top bar, over three panes: a 224 px sidebar (accounts, folders,
labels of the chosen account), the conversation list (30% of the width, at least 340 px) and the reader.
Below 1100 px the list and the reader share one pane, and the reader gets a back button. The window does
not go below 900 x 600 (600 x 400 at 150% zoom).

## Components
- Inbox row: the chat's name or the mail's subject with how long ago, one or two lines of what it is
  about, then who it is from, Important (mint) or Not important, and the reason. Rows that are not
  important are outlined instead of filled, like stories set aside. A flag button at the right is the
  owner's own mark (pressed: accent fill); a chevron shows that the row opens in place.
- Open chat: bubbles in a well, the owner's own to the right in the accent fill, others to the left with
  the sender's name in mint; below it one text box and one accent Send button.
- Linking card: a well holding the explanation, the risk in a warning notice, a checkbox
  that enables the one button; then the code on a white rounded square (the only white surface in the
  app, because scanners need the contrast) beside three numbered steps.
- Brief entry: a borderless card with the title (opens the source), one or two sentences, a muted line
  led by a small mint WHY, then the source tag and signals. Save, more like this, less like this and
  dismiss are icon buttons at the top right of every story, here and in the Library. The next step of an
  opportunity or a message is one accent-filled button at the end of the foot.
- Opportunity facts: a two-column well. The deadline shows the date, how far it is (a warning within a week)
  and whether Envoy read it on the opportunity's own page or it is not confirmed.
- Lanes are named in colour only as text in Library rows (blue knowledge, amber opportunity, mint mail);
  stories set aside are outlined instead of filled and say why.
- Section labels are small (`group`) uppercase muted text with a count chip; choices among a few (which
  opportunities, which stories, a decision) are segmented buttons.
- Sources are rows: switch, name with the state of the last read (as an error with an icon when it failed), kind,
  interval, story count, remove.
- Settings saves the form as a whole from a bar that stays at the bottom of the panel; keys are stored one
  at a time and never shown again.
- Buttons: shaded fill (`.btn`), one primary per area with an accent fill, quiet text buttons for lesser
  actions, transparent icon buttons in rows and toolbars. The icon sits in a square start slot.
- List row: two lines. Sender, message count, star and date above; subject and snippet on one line below,
  with the account tag at the end when all accounts are shown. Unread rows have a mint dot, heavier text
  and a mint date. Actions (star, read state, archive, bin) appear over the right end on hover or focus.
- Accounts are told apart by one colour each, in the order they were added, always next to their name.
- Reader: subject and account tag, then Archive and Bin with labels (icons only when the pane is under
  560 px), a divider, and the read and star toggles. Messages are cards; older read messages fold to one
  line. HTML messages are shown on white, as written; plain text uses the theme.
- States: list placeholders while loading; the kit's `.empty` where there is nothing or loading failed; its `.notice` for what
  stays true until it is dealt with (an unreachable server, an expired sign-in, hidden images, a missing model), with the action
  beside it; a toast at the bottom right when an action failed or an undo was made.
- What takes something out of the list shown has a toast with Undo: archiving, moving to the bin, dismissing a story, a decision on an
  opportunity, marking a message not important, clearing a filter, removing a source.
- Undo is the kit's `<UndoButton>`, in toasts and in the Assistant's Changes. Once done it stays, dimmed, and the line
  beside it says "undone". "Undo all" and "Undo the rest" look the same (`src/app/assist/Undo.tsx`).
- Hover boxes: the kit's tooltip for every `[data-tooltip]` control, never the browser's `title`.
- Controls: search fields, lists, number and time boxes, switches, segmented choices and toasts are the kit's. An emptied
  search field shows the whole list again; words are searched for with Enter. None is drawn by
  the browser. The shared Models page is drawn with them too. Envoy never sets a `--t-` or
  `--ui-` value and does not restyle the kit's classes, so they look the same in every application.
- Appearance stands in Settings outside the form: it applies at once, the form waits for Save.

- Ask bar: one glass input above every view, at most 760 px, with the Assistant's icon in the accent. Its
  border turns accent with focus; "Working" or "n need you" sits beside the send button.
- Assistant page: requests newest first; the newest is larger and tinted with the accent. A question is a
  framed accent block, an approval is tinted as a warning, and both keep their line breaks. Changes are grouped by request,
  each with Undo. Cards and wells on the page and in its dialogs are clear or mixed from the accent, never
  gray (the owner asked for this about the newest request; applying it to the other cards is the agent's
  choice). The controls on them are the kit's.

## Accessibility
Every action is a button with a name; arrow keys move through the list; `/` focuses search; with a
conversation open, `E` archives, `Delete` bins, `S` stars, `U` toggles read, `Esc` closes. Animations
and transparency follow Windows unless set in Settings; "Increase contrast" strengthens text and lines.
