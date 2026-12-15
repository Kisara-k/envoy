---
id: 2026-12-15-mail-client-becomes-digest-app
title: The mail client becomes the digest app Envoy
date: 2026-12-15
kind: decision
summary: Mailroom stops being a product of its own: it is renamed Envoy and becomes a personal digest app in which mail is one source; writing mail is dropped.
tags: [scope, product]
decided-by: owner
owner-words: "Rename it to Envoy, fully build / extend the application end to end." (2026-12-15)
related: [2026-12-10-tauri-shell-over-core-crate]
---

# The mail client becomes the digest app Envoy

## Context
Mailroom was built as a combined window for several Gmail accounts with a mail library kept separate from
the window, so that an assistant could use the same operations later. The owner then described the real
goal: an application that reads mail, news, Reddit and X and tells them what is worth their attention.
The first recommendation (agent, 2026-12-15) was a separate digest app with Mailroom kept as it was.

## Decision
The owner rejected the separate app on 2026-12-15: a plain multi-account Gmail client adds nothing over
existing clients, and "the whole point of mailroom was to support this application". The same repository
becomes the digest app, named Envoy by the owner. The mail library is kept as one source and the mail
window stays as a secondary view for acting on what a brief surfaces. Writing, replying and forwarding
(the former milestone M2) are dropped; the window links out to Gmail instead. Dropping writing was
the agent's choice: the owner's words did not cover it.
Correction (2026-12-16): owner-words now quotes one message instead of joining two.

## Alternatives considered
- A separate digest app depending on the mail library, Mailroom unchanged: rejected by the owner as two
  apps to maintain where one has no value alone.
- Adopting an existing digest project (Horizon, auto-news) and adding mail to it: they are Python services
  without multi-account Gmail, and the owner's siblings are Tauri apps; their pipeline shape (collect,
  merge, score, enrich, brief) was taken as the reference instead.

## Evidence
- reported: comparable projects and their features, from their READMEs and the owner's research notes,
  read 2026-12-15 (github.com/Thysrael/Horizon, github.com/finaldie/auto-news, github.com/eschnou/morningdeck).
- verified: no real account had been connected (PLAN T1 open), so the rename of the data folder and the
  credential service needed no migration.

## Consequences
- SPEC gains R12 to R22; R1 to R11 stay. The real-Gmail checks of M1 remain open.
- The data folder, credential service and environment variable are named after Envoy.
- A local store of collected items now exists beside the mail cache; the rule "no local mail replica"
  still holds for the mail window.
