---
id: 2026-12-22-franziska-reads-everything
title: Franziska reads everything the owner can read in Envoy, mail included
date: 2026-12-22
kind: decision
summary: The running tray app serves nine functions to Franziska on this computer: full reading, handing over requests, guarded changes.
tags: [franziska, mcp, security, mail]
decided-by: owner
owner-words: "anything I can read on the three applications, Francisca should be able to read" (2026-12-22)
related: [2026-12-22-assistant-does-the-work, 2026-12-15-read-only-mode, 2026-12-10-tauri-shell-over-core-crate]
---

# Franziska reads everything the owner can read in Envoy, mail included

## Context
SPEC S4 and R11 kept the way open for an MCP server. The owner decided that Franziska, their assistant
application, has full reading access and only rewords and delegates work: "The actual work process
should be done by each application." (2026-12-22). On her changes the owner said: "for any like highly
sensitive and destructive edits that can be like passed through an approval if Francisca does them"
(2026-12-22).

## Decision
While Envoy runs, Franziska can read briefs, stories, sources, the inbox, and the mail and chats of
every connected account, including accounts not switched on for Envoy's own models. Work she hands
over is done by Envoy's Assistant with Envoy's presets and record of changes.

The agent chose, and these are not the owner's decisions:
- The nine functions and the MCP transport of the shared `agent-kit` library, served by the tray app
  on `127.0.0.1` behind a token that is new at each start; no separate server program.
- `--background` is accepted as the hidden start.
- A setting `franziska_access`, on by default, that she cannot change.
- She can never read a key, switch read-only mode off, add, remove or reconnect an account or the
  WhatsApp link, change Gmail or send a message. Mail triage and replies are not offered as actions.
- Removing a source by her own action, and switching off a mail or WhatsApp source, ask in Envoy.

## Alternatives considered
- A server as its own program on the libraries: a second process on the same data and a second place
  for the rules.
- Limiting her reading to accounts switched on for the model: against the owner's words.
- Letting her turn read-only off after an approval: one question would open Gmail changes and sending.

## Evidence
Reported: `agent-kit` `docs/INTERFACES.md` section 4. Nothing was built when this was written.

## Consequences
SPEC S15, R35, AC36, AC39; S4 and R11 refined; the list of where data goes names Franziska. Open
risks, none accepted by the owner and not yet told to them in these words: mail and chats of every
account go wherever Franziska's own model runs; any program running as this Windows user can read
the connection token and then read the same.
