---
id: 2026-12-22-assistant-does-the-work
title: Envoy's own Assistant carries out instructions; the brief stays a pipeline without tools
date: 2026-12-22
kind: decision
summary: Envoy gets an instruction box and an agent with tools over DigestService; the judging and brief steps keep no tools; little is an approval.
tags: [ai, assistant, llm, security]
decided-by: owner
owner-words: "The actual work process should be done by each application." (2026-12-22)
related: [2026-12-15-fixed-pipeline-with-two-model-steps, 2026-12-22-models-are-settings, 2026-12-22-track-and-undo, 2026-12-22-franziska-reads-everything, 2026-12-22-one-write-layer]
---

# Envoy's own Assistant carries out instructions; the brief stays a pipeline without tools

## Context
The 2026-12-15 pipeline record says the model has no tools and rejects an agent. The owner then
approved a plan for all their applications (`C:\Dev\Agentic\Reports\agent-backbone.md`) in which each
application has an instruction box and its own AI, and asked for it in Envoy now: "also proceed with
implementation in the other two applications, endroll and envoy" (2026-12-22). On stopping points the
owner said: "don't just make everything as an approval unless it is actually necessary" and "adding
approvals or unnecessary stopping points is not a cheap, low cost risk mitigation." (2026-12-22).

## Decision
Envoy has an Assistant that works out the steps and makes changes itself. This refines the
2026-12-15 record and does not replace it: collecting, judging and writing the brief remain a fixed
pipeline of single requests with a fixed form and no tools, because they read text from strangers.
Only the Assistant has tools.

The agent chose, and these are not the owner's decisions:
- The Assistant's tools call `DigestService` only: no database, mail change, WhatsApp link or network
  of their own. Reason: one place enforces every rule.
- It never sends, replies or applies, cannot switch read-only mode off, has no tool for accounts or
  keys, and gets mail and chat text only for sources switched on (SPEC R17 and R24 hold at the tool).
- It may add a source only at an address found in the owner's own words or the starter list.
- Approval only for: erasing a change for good, removing more than three sources unasked, and
  switching off a mail or WhatsApp source. Everything else is done and shown with Undo.
- Requests run one at a time from a saved queue in a new crate, `envoy-assist`.
- "Find sources" with web search is left for the next milestone.

## Alternatives considered
- Franziska's model doing the work in Envoy's data: rejected by the owner's words above.
- Giving the pipeline steps tools too: rejected, they read hostile text and need none.
- An approval before every change by the Assistant: rejected by the owner's words on stopping points.

## Evidence
Reported: the backbone plan, reviewed before this was written. Verified in code on 2026-12-22 (commit
`a8dde5d`): the pipeline calls a model in exactly two places and passes no tools. Nothing of the
Assistant was built when this was written.

## Consequences
SPEC S13, R30, R31, R33, R34, R36, AC33 to AC35. ARCHITECTURE D5, `security.md` and the rule in
`.claude/rules/mail-code.md` ("the model gets no tools") are reworded at the end of the milestone to
name the pipeline. Open risks, none accepted by the owner: text written for the model in mail of a
switched-on source can cause a wrong change without a question, visible in the record and undoable;
a source address the owner pasted from an untrusted place is still requested by a collector.
