---
id: 2026-12-15-read-only-mode
title: Read-only mode enforced by the mail and WhatsApp services
date: 2026-12-15
kind: decision
summary: A read-only setting, on by default, makes MailService and Link refuse every Gmail change and WhatsApp send; the shell copies the setting into both.
tags: [security, gmail, whatsapp, settings]
decided-by: owner
owner-words: "in a safe way that at this stage it is read only, so nothing on gmail or whatsapp will be changed ... there should be like some guardrails in the application which when turned on, it makes it read only from the application side." (2026-12-15)
related: [2026-12-15-whatsapp-as-a-linked-device, 2026-12-10-gmail-rest-api-with-desktop-oauth]
---

# Read-only mode enforced by the mail and WhatsApp services

## Context
Before connecting real Gmail accounts and WhatsApp, the owner asked on 2026-12-15 for Envoy to be read
only "at this stage", and then for a guardrail inside the application that makes it read only when
turned on, rather than relying on Google's permission. Until then opening an unread conversation marked
it read in Gmail, and the mail actions and the WhatsApp reply box were always available.

## Decision
- A `read_only` setting, on by default and for settings saved before it existed (`#[serde(default)]`).
  The owner asked for the guardrail; on-by-default was the agent's choice, to match "at this stage".
- `MailService` and `Link` each hold an `AtomicBool` that starts set. `modify_thread` (the only path to a
  Gmail change) and `send_text` (the only path to a WhatsApp send) refuse with a `ReadOnly` error while
  it is set, before any request leaves.
- The shell copies the setting into both at start and in `save_settings`. The window skips mark-read on
  open, refuses actions in its store, and hides the action buttons, keys and the reply box.

## Alternatives considered
- Check the setting in the Tauri commands only: simpler, but anything later calling the libraries
  directly (an MCP server) would bypass it, and the rules keep logic out of the shell.
- Make `envoy-mail` and `envoy-whatsapp` read the digest settings: impossible without a dependency cycle
  (digest depends on both).
- Ask Google for `gmail.readonly` instead: a stronger guard for mail, but it needs a fresh sign-in each
  time the mode changes and does nothing for WhatsApp. Left possible for later.
- Hide the controls in the window only: not a guardrail.

## Evidence
`cargo test -p envoy-mail --test actions`, `cargo test -p envoy-whatsapp --features link --test link`,
`cargo test -p envoy-digest --lib model` and `pnpm test` cover AC28.

## Consequences
- Google still grants `gmail.modify`; read-only mode is Envoy's own guard.
- Tests that exercise mail actions open the service up in `tests/support` (`ready`).
- With the mode on, the Inbox shows a note in place of the reply box.
