---
id: 2026-12-10-cache-by-history-id
title: Cache by history id instead of a local replica
date: 2026-12-10
kind: decision
summary: No local mail replica: lists and conversations are fetched on demand and cached by Gmail's per-conversation history id.
tags: [sync, cache]
decided-by: agent
---

# Cache by history id instead of a local replica

## Context
The window needs a combined, current list across accounts (R3, R9) without spending Gmail quota on mail
that has not changed (N2). Gmail's conversation list returns only id, snippet and history id per row, so
each new row costs one more request for its sender, subject and labels.

## Decision
Gmail stays the source of truth. A list asks Gmail for a page of conversation ids per account, and a row is
fetched only when its history id differs from the cached one. Open conversations are cached the same way.
Accounts are merged page by page: a row is shown once no account that still has pages can deliver anything
newer. A refresh reloads the first page and resets the position. The front end looks again every minute.

## Alternatives considered
- Full local replica kept current with `users.history.list`: needs label membership stored for every view,
  cannot keep searches current, and still needs a full resync when the history (about a week) runs out.
  Worth revisiting only for offline search.
- Push through Cloud Pub/Sub `users.watch`: needs a topic and weekly renewal; Google recommends polling
  for installed apps.
- IMAP IDLE: see 2026-12-10-gmail-rest-api-with-desktop-oauth.

## Evidence
- reported: quota costs (threads.list 10 units, threads.get 40, 120 for full; 6,000 units a minute per
  user) and the sync guidance, from developers.google.com/workspace/gmail/api (reference/quota,
  guides/sync, guides/push), read 2026-12-10.
- verified: `cargo test -p mailroom-core --test listing` shows an unchanged refresh costs one request per
  account and a changed conversation exactly one more, against the stand-in server.
- unknown: that Gmail moves a conversation's history id on every label change made elsewhere. The API
  reference describes it as the last history record that modified the thread; it has not been observed
  against real Gmail yet (SPEC AC12).

## Consequences
- Conversations below the first page are not refreshed until the list is reloaded.
- After the app's own actions the cached row is dropped, so its state never depends on the unknown above.
- Offline, only lists and conversations seen before are available.
