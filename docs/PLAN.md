---
status: active
updated: 2026-12-10
---

# Plan

The current implementation plan: milestones and the tasks of the current milestone. Requirements are
in [SPEC.md](SPEC.md) and design in [ARCHITECTURE.md](ARCHITECTURE.md). Detailed plans for a milestone
go in [plans/](plans/README.md); finished ones move to `plans/archive/`. Completed work is recorded in
[HANDOFF.md](HANDOFF.md) and `history/`, not kept here.

## Milestones
| Id | Goal | Covers | Status | Detailed plan |
|---|---|---|---|---|
| M1 | Connect accounts, combined list, read, triage | R1-R11, AC1-AC12 | active | none (tasks below) |
| M2 | Write, reply and forward; download attachments; inline images | needs new requirements in SPEC | planned | none yet |
| M3 | MCP server on the core (list, search, read, triage, later draft) | S4, R11 | planned | none yet |

Status: `planned`, `active`, `done`. Each milestone leaves the repository working and demonstrable.

## Current milestone: M1
`needs` lists task ids that must finish first. Mark independent tasks `[P]`; they need `owns` (paths
only that task may edit) and a frozen shared interface. Tick a task only after its check has passed.
Built and checked against the stand-in server and sample data; what remains needs the owner's Google
project.
- [ ] T1 First real sign-in - needs: the owner's OAuth client (README "Connect Gmail"); done when: two real accounts are connected and the combined inbox, reading and each action work; verify: SPEC AC12 by hand in `pnpm app:dev` or the release build
- [ ] T2 Confirm history ids move on changes made elsewhere - needs: T1; done when: marking a conversation read in Gmail's web page shows in Mailroom within a minute; verify: by hand; if it does not, add a `users.history.list` check per refresh (record the finding)
- [ ] T3 Inspect message display in the packaged window - needs: T1; done when: an HTML newsletter keeps its inline styles, images stay blocked until asked for (WebView2 developer tools, Network), and links open in the browser; verify: by hand, then tick the window part of AC6
- [ ] T4 Check real header encoding - needs: T1; done when: a subject and sender with non-ASCII characters read correctly in list and reader; verify: by hand

## Checkpoints
- C1 after T1-T4: M1 is done. Tick AC12, set SPEC `status: accepted`, archive the handoff, and write the
  M2 requirements with the owner.

## Parallel work and ownership
Sequential.

## Open questions
- Should the mail cache be encrypted, or is the Windows account boundary enough (see security.md)?
- M3: should the MCP server run inside the window process or as its own program beside it?
