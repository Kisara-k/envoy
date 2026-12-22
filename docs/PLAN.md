---
status: active
updated: 2026-12-22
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
| M2 | Envoy: sources, judging, daily brief, opportunities, mail insight, background runs, digest views | R12-R22, AC13-AC22 | built; checks against real services paused (below) | none (tasks below) |
| M3 | Instructions carried out by Envoy's own Assistant, tracked changes with undo, model presets, Franziska's access | S13-S16, R28, R30-R37, AC29-AC39 | active | [plans/m3-assistant.md](plans/m3-assistant.md) |
| M4 | "Find sources" (an agent with web search that proposes sources and checks deadlines); weekly review | - | planned | none yet |

Status: `planned`, `active`, `done`. Each milestone leaves the repository working and demonstrable.

## Open from M1 (need the owner's Google project)
- [ ] T1 First real sign-in - needs: the owner's OAuth client (README "Connect Gmail"); done when: two real accounts are connected and the combined inbox, reading and each action work; verify: SPEC AC12 by hand
- [ ] T2 Confirm history ids move on changes made elsewhere - needs: T1; verify: by hand; if not, add a `users.history.list` check per refresh (record the finding)
- [ ] T3 Inspect message display in the packaged window - needs: T1; then tick the window part of AC6
- [ ] T4 Check real header encoding - needs: T1

## Current milestone: M3
Tasks, waves and owned paths are in [plans/m3-assistant.md](plans/m3-assistant.md). In short:
- [x] A0 One write layer and events (alone), then C1 the shared library copied in (coordinator)
- [x] A1 Models - with A2 History
- [x] A3 Data for the examples (view filter, noise share, last seen) - with A4 Requests queue
- [x] A5 Assistant - with A6 Instruction box, requests and history in the window
- [x] A7 Connection for Franziska
- [ ] A8 Live walk, release build, documents (coordinator) - left: release build in the main checkout after
  the merge; AC38 choosing a model on the Models page; AC39 once Franziska offers Envoy

## Checkpoints
- C1 after A0 and the library: `pnpm verify` green with unchanged behaviour.
- C2 after A1 and A2: a brief through presets with a scripted model; undo on plain changes.
- C3 after A5 and A6: "drop the noisy feeds" works in the window on a scripted model and is undone.
- C4 after A7: the same through a test client. C5 after A8: live walks and the release build.

## Parallel work and ownership
See the plan's waves. Hotspot files have one owner per wave; `Cargo.toml`, lockfiles and `docs/**` are
the coordinator's.

## Paused from M2 (need the owner's services, phone or keys)
M2 is built and checked against stand-ins. These stay open and are not worked on during M3:
- [ ] D7 Command line - open: print a real brief with `show` (needs presets chosen on the Models page)
- [ ] D9 Front end - open: a keyboard pass through every view, then tick AC11
- [ ] D11 First real brief - needs: the owner's profile and presets (README "First brief"); verify: AC22, and the tray, notification and autostart by hand in the window
- [ ] D12 Reddit and X against the real services - needs: the owner's keys
- [ ] D14 WhatsApp with the owner's phone - needs: the owner (README "WhatsApp")
- Also open: AC19 (schedule test and `envoy-cli run` by hand) and the window part of AC6.

## Open questions
- Should the two databases be encrypted, or is the Windows account boundary enough (see security.md)?
- Can a personal Reddit API client still be registered (see ARCHITECTURE risks)?
