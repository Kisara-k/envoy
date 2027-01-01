---
id: 2027-01-02-undo-for-the-bin
title: Moving to the bin can be undone, and Restore really takes mail out of the bin
date: 2027-01-02
kind: decision
summary: Restore only added the inbox label; it now uses Gmail's untrash request, and Undo gives each message the labels it had before the bin.
tags: [gmail, mail, undo, ui]
decided-by: agent
related: [2027-01-01-shared-parts-from-theme-kit-5-13, 2026-12-22-track-and-undo]
---

# Moving to the bin can be undone, and Restore really takes mail out of the bin

## Context
The owner asked for Undo in the applications where it is reasonable, without needless complexity (2027-01-02). Which actions
have it is the agent's choice.

Google's reference (read 2027-01-02) has `threads.untrash`: "Removes the specified thread from the trash", with an empty body
and the scope `gmail.modify`, which Envoy has. It does not say which labels come back, nor that adding `INBOX` takes a
conversation out of the bin, which is all that Restore did.

## Decision

| What | Before | Now | Why |
|---|---|---|---|
| Restore in the bin | Added `INBOX` | `untrash`, then `INBOX` | The documented request |
| Move to bin | Gone without a word | "Moved to bin" with Undo | Easily done by mistake |
| Move to inbox from Spam | Added `INBOX`, kept `SPAM` | Removes `SPAM` too | The same fault as Restore |
| Delete key in the bin | Sent the request again | Nothing | Undo would have meant nothing there |
| Undo in Changes and Requests | Envoy's own button, "Undone" when done | The kit's; "undone" in the line beside it | One look |

Before moving a conversation, `MailService` reads the labels of each message and keeps them in memory until the undo or the
end of the program. Undo calls `untrash`, reads the labels again and adds to each message only what it lacks. A message that
was in the bin before goes back there. Read and starred stay as they are, since they can be changed in the bin.

Without Undo: removing a mail account, a stored key or the WhatsApp link (sign-ins), sending on WhatsApp (outside Envoy),
switching a mail or WhatsApp source off (what was collected is deleted), erasing a recorded change (final on purpose), and
what its own control takes back (star, read, save, switches). Settings and the profile have theirs in Changes.

## Alternatives considered
- `threads.modify` with the labels the conversation had: it labels every message, so sent replies would land in the inbox.
- Keeping the labels on disk: Undo is only offered right after the move, and Restore serves later.

## Consequences
Moving to the bin makes one more request to Gmail. None of this was tried against real Gmail.
