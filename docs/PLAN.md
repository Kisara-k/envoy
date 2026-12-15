---
status: active
updated: 2026-12-15
---

# Plan

The current implementation plan: milestones and the tasks of the current milestone. Requirements are
in [SPEC.md](SPEC.md) and design in [ARCHITECTURE.md](ARCHITECTURE.md). Detailed plans for a milestone
go in [plans/](plans/README.md); finished ones move to `plans/archive/`. Completed work is recorded in
[HANDOFF.md](HANDOFF.md) and `history/`, not kept here.

## Milestones
| Id | Goal | Covers | Status | Detailed plan |
|---|---|---|---|---|
| M1 | Connect accounts, combined list, read, triage | R1-R11, AC1-AC12 | built; real-Gmail checks open (T1-T4) | none (tasks below) |
| M2 | Envoy: sources, judging, daily brief, opportunities, mail insight, background runs, digest views | R12-R22, AC13-AC22 | active | none (tasks below) |
| M3 | MCP server on both libraries; weekly review; proposing new sources | S4, R11 | planned | none yet |

Status: `planned`, `active`, `done`. Each milestone leaves the repository working and demonstrable.

## Open from M1 (need the owner's Google project)
- [ ] T1 First real sign-in - needs: the owner's OAuth client (README "Connect Gmail"); done when: two real accounts are connected and the combined inbox, reading and each action work; verify: SPEC AC12 by hand
- [ ] T2 Confirm history ids move on changes made elsewhere - needs: T1; verify: by hand; if not, add a `users.history.list` check per refresh (record the finding)
- [ ] T3 Inspect message display in the packaged window - needs: T1; then tick the window part of AC6
- [ ] T4 Check real header encoding - needs: T1

## Current milestone: M2
`needs` lists task ids that must finish first. Tick a task only after its check has passed.
- [x] D1 Digest library foundation: model, store, text helpers, schedule decision - done when: `cargo test -p envoy-digest` passes unit tests for canonical links, title similarity, HTML to text and what is due
- [x] D2 Collectors: feed, Hacker News, Devpost, watched page, Reddit, X - needs: D1; verify: AC13, AC14
- [x] D3 Model client and judging - needs: D1; verify: AC15, AC21
- [x] D4 Brief: shortlist, page reading, compose, limits, Markdown, opportunities - needs: D3; verify: AC16, AC17
- [x] D5 Mail as a source and forgetting an account - needs: D2; verify: AC18
- [x] D6 Library queries and export - needs: D1; verify: AC20
- [ ] D7 Command line - built; `run` collected 92 stories from the nine starter sources on 2026-12-15; open: print a real brief with `show` (needs a model engine set up)
- [x] D8 Shell: digest commands, schedule tick, tray, notification, autostart - needs: D4; verify: `cargo check -p envoy`, then by hand in `pnpm app:dev`
- [ ] D9 Front end: navigation, Today, Opportunities, Library, Sources, Settings, sample data - built and looked at on sample data at 900 x 600 and 1440 x 900; open: a keyboard pass through every view, then tick AC11
- [ ] D11 First real brief - needs: the owner's profile and Claude Code signed in (README "First brief"); verify: AC22, and D8 by hand in the window (tray, notification, autostart)
- [x] D13 WhatsApp link, chats as a source, Inbox with importance marks, replies - verify: AC23 to AC26
- [ ] D14 WhatsApp with the owner's phone - needs: the owner (README "WhatsApp"); check receiving, group names, that the phone still notifies and shows no read receipts, a reply, unlinking
- [ ] D12 Reddit and X against the real services - needs: the owner's keys; both collectors have only met stand-ins
- [x] D10 Documents: security, README "First brief", design notes, history, handoff - needs: all

## Checkpoints
- C1 after D1-D6: the library is complete and `cargo test -p envoy-digest` is green.
- C2 after D7: a real collection from public sources works from the command line.
- C3 after D8-D9: the window shows every view on sample data and builds as a release.
- C4 after D10: `pnpm verify` green; what needs the owner (keys, real accounts) is listed in the handoff.

## Parallel work and ownership
Sequential: one writer. The library's interface is still moving while it is built, and the shell and
front end mirror it by hand, so splitting would cost more in rework than it saves.

## Open questions
- Should the two databases be encrypted, or is the Windows account boundary enough (see security.md)?
- M3: should the MCP server run inside the window process or as its own program beside it?
- Can a personal Reddit API client still be registered (see ARCHITECTURE risks)?
