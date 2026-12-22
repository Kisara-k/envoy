---
name: Envoy
description: A dark reading and working tool with tinted glass panels, after the owner's image-translate page.
colors:
  canvas: "#131514"
  baseTint: "#1e3a30"
  accentChoice: "#5fd3a8"
  text: "#f3f6f4"
  mutedText: "#b4bcb7"
  danger: "#ffb9c6"
  accountTones: ["#5fd3a8", "#6cb6ff", "#f0b35b", "#f08fb0", "#b79cff", "#7fd7e6", "#d6c36a", "#f29a76"]
rounded:
  panel: 17px
  card: 12px
  controls: 9px-10px
motion:
  controls: 140ms
  dialog: 170ms
---

# Design

Tokens live in `src/design/app.css` (`.workspace` custom properties); the views outside mail are styled in
`src/design/views.css` from the same tokens. This file records the decisions.

## Direction
Given by the owner: the glass look of the image-translate page. A deep dark canvas lit by two soft radial
gradients (base tint, accent), frosted panels with a hairline border (white at 13%), a soft shadow and a
faint top sheen. Green default: deep green tint, mint accent. The token values were copied from that
page's stylesheet, so the direction is the owner's reference, not researched from other mail clients; the
three-pane mail layout itself is the common one. Selected states have an accent fill and an accent border
at 35%. Message cards and banners have no border.

## Layout
Top bar: brand, a switch between the views (Today, Inbox, Opportunities, Library, Mail, Sources, Assistant), the state of a
running collection, Settings. Below 1100 px only the current view keeps its label; the others show their
icon with a hover box.

Today, Inbox, Opportunities, Library, Sources, Assistant and Settings are one scrolling page with a centred glass panel (900
px at most, 760 px for Settings). Today adds a 296 px side column (deadlines this week, collection state,
earlier briefs) that moves below the brief under 1100 px.

Mail adds search, check for mail and Accounts to the top bar, over three panes: a 224 px sidebar (accounts, folders,
labels of the chosen account), the conversation list (30% of the width, at least 340 px) and the reader.
Below 1100 px the list and the reader share one pane, and the reader gets a back button. The window does
not go below 900 x 600.

## Components
- Inbox row: the chat's name or the mail's subject with how long ago, one or two lines of what it is
  about, then who it is from, Important (mint) or Not important, and the reason. Rows that are not
  important are outlined instead of filled, like stories set aside. A flag button at the right is the
  owner's own mark (pressed: accent fill); a chevron shows that the row opens in place.
- Open chat: bubbles in a well, the owner's own to the right in the accent fill, others to the left with
  the sender's name in mint; below it one text box and one accent Send button.
- Linking card: a well holding the explanation, the risk in an amber-tinted box with an icon, a checkbox
  that enables the one button; then the code on a white rounded square (the only white surface in the
  app, because scanners need the contrast) beside three numbered steps.
- Brief entry: a borderless card with the title (opens the source), one or two sentences, a muted line
  led by a small mint WHY, then the source tag and signals. Save, more like this, less like this and
  dismiss are icon buttons at the top right of every story, here and in the Library. The next step of an
  opportunity or a message is one accent-filled button at the end of the foot.
- Opportunity facts: a two-column well. The deadline shows the date, how far it is (amber within a week)
  and whether Envoy read it on the opportunity's own page or it is not confirmed.
- Lanes are named in colour only as text in Library rows (blue knowledge, amber opportunity, mint mail);
  stories set aside are outlined instead of filled and say why.
- Section labels are small uppercase muted text with a count chip; choices among a few (which
  opportunities, which stories, a decision) are segmented buttons with the selected state of nav items.
- Sources are rows: switch, name with the state of the last read (red with an icon when it failed), kind,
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
- States: list placeholders while loading, banners above the list for an unreachable server or an expired
  sign-in with the action beside them, a short notice at the bottom when an action is undone.
- Hover boxes: one styled popover for every `[data-tip]` control, never the browser's `title`.

- Ask bar: one glass input above every view, at most 760 px, with the Assistant's icon in the accent. Its
  border turns accent with focus; "Working" or "n need you" sits beside the send button.
- Assistant page: requests newest first; the newest is larger and tinted with the accent. A question is a
  framed accent block, an approval amber, and both keep their line breaks. Changes are grouped by request,
  each with Undo; checkboxes are accent outlines. Nothing on the page, its dialogs or the ask bar has a
  neutral gray fill: fills are clear or mixed from the accent (the owner asked for this about the newest
  request; applying it to the rest is the agent's choice).

## Accessibility
Every action is a button with a name; arrow keys move through the list; `/` focuses search; with a
conversation open, `E` archives, `Delete` bins, `S` stars, `U` toggles read, `Esc` closes. Reduced motion
turns transitions off; reduced transparency makes panels solid.
