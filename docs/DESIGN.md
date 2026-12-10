---
name: Mailroom
description: A dark working tool with tinted glass panels, after the owner's image-translate page.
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

Tokens live in `src/design/app.css` (`.workspace` custom properties); this file records the decisions.

## Direction
Given by the owner: the glass look of the image-translate page. A deep dark canvas lit by two soft radial
gradients (base tint, accent), frosted panels with a hairline border (white at 13%), a soft shadow and a
faint top sheen. Green default: deep green tint, mint accent. The token values were copied from that
page's stylesheet, so the direction is the owner's reference, not researched from other mail clients; the
three-pane mail layout itself is the common one. Selected states have an accent fill and an accent border
at 35%. Message cards and banners have no border.

## Layout
Top bar (brand, search, check for mail, Accounts) over three panes: a 224 px sidebar (accounts, folders,
labels of the chosen account), the conversation list (30% of the width, at least 340 px) and the reader.
Below 1100 px the list and the reader share one pane, and the reader gets a back button. The window does
not go below 900 x 600.

## Components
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

## Accessibility
Every action is a button with a name; arrow keys move through the list; `/` focuses search; with a
conversation open, `E` archives, `Delete` bins, `S` stars, `U` toggles read, `Esc` closes. Reduced motion
turns transitions off; reduced transparency makes panels solid.
