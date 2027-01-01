---
updated: 2027-01-02
branch: main
history: [2026-12-22-assistant-does-the-work, 2026-12-22-franziska-reads-everything, 2026-12-22-models-are-settings, 2026-12-22-track-and-undo, 2026-12-22-one-write-layer, 2026-12-22-replay-only-on-resume, 2026-12-22-arrived-lists-stories, 2026-12-22-no-gray-fill, 2026-12-24-close-destroys-the-window, 2026-12-24-appearance-from-theme-kit, 2026-12-24-library-values-everywhere, 2026-12-25-each-change-says-what-undo-does-not-bring-back, 2026-12-27-density-font-text-size-and-zoom, 2027-01-01-shared-parts-from-theme-kit-5-13, 2027-01-02-undo-for-the-bin]
plan: docs/plans/m3-assistant.md
---

# Handoff

Current development state, written so a different person or coding agent can continue without the
previous conversation. Overwrite it at each handoff (git keeps earlier versions). Durable decisions
go to `docs/history/`, not here.

## Goal
Deliver what [SPEC.md](SPEC.md) specifies. Milestone M3 (Envoy's Assistant, undo, model presets,
Franziska's access) is built; what is left of it is listed under Next steps.

## Constraints
- Requirements and criteria are in [SPEC.md](SPEC.md); design in [ARCHITECTURE.md](ARCHITECTURE.md).
- Tests never call Google, a source or a model. Live checks use the development build, the Claude provider
  with the smallest model, public sources and no accounts.
- `crates/agent-kit`, `src/agent-kit`, `crates/theme-kit` and `src/theme-kit` are copies of shared libraries: never edit them, and never run `cargo fmt --all`.
- WhatsApp is an unofficial client against WhatsApp's terms. Only the owner links an account. Never add
  automatic sending, presence or read receipts.
- `docs_temp/` holds the owner's own notes; never commit it.

## State
- [verified 2026-12-22] `pnpm verify` and `pnpm app:build` passed. AC16, AC21 and AC29 to AC36 are covered
  by that run.
- [verified 2026-12-22, development build] Models page and four tasks; the ask bar in every view; a request
  adding sources and collecting; a follow-up "collect again"; "what did I miss" naming new stories; an
  approval listing four sources one to a line; a brief written; "drop the noisy feeds" switching off one
  source and its undo; undo of one, of several and of a request.
- [verified 2026-12-22, browser on sample data] AC37 at 900 x 600 and 1440 x 900, with keyboard reach of
  every control and keyboard activation of select, undo, approve, send and clear filter.
- [verified 2026-12-24] `pnpm verify` and `pnpm app:build` passed with the shared appearance.
- [verified 2026-12-24, browser on sample data] AC40's views: every view, dark and light at 1440 x 900 and
  900 x 600; at 1440 x 900 also square with full borders, round without borders, and another accent with
  more contrast. Keyboard use of the new switches, number and time boxes and lists.
- [verified 2026-12-24, browser on sample data] The shared Models page with the kit's controls and the views without
  Envoy's own control styles: dark and light, 1440 x 900 and 900 x 600.
- [verified 2026-12-24, development build] Light mode, corners, a saved preset and a change made by hand in the
  file apply at once; light stays after a restart, with a light title bar. The styles are on the page before
  its content; the opening itself was not filmed.
- [verified 2026-12-25, development build with test data] Changes says for each entry what undo does not bring back;
  one that cannot be undone has no Undo. Mail and WhatsApp entries are checked by tests only.
- [verified 2026-12-27] `pnpm verify` and `pnpm app:build` passed with density, font, text size and zoom.
- [verified 2026-12-27, browser on sample data, dark] Every view compact, with text at 130%, and at the widths that zoom
  150 and 70% give, also for a 900 x 600 window: nothing cut off or overlapping.
- [verified 2026-12-27, release build with an empty data folder] Zoom changes the window from Settings and with Ctrl +, -
  and 0, and is there after a restart; density, text size and font apply at once.
- [verified 2027-01-01, browser on sample data] theme-kit 5.14.0: every view at 1500 and 1000 px with the kit's
  `check_layout.js`, and Undo in notifications.
- [verified 2027-01-02, browser on sample data] theme-kit 5.16.0: every Undo clicked through, also two moves to the bin in a
  row, and Restore in the bin; nine views in light mode. Undoing the removal of a source: a test against a temporary database.
- [not observed] Undo for the bin against real Gmail (tests use the stand-in), and real mail at the new settings.
- [not observed] AC38's step of choosing a model on the Models page: the three presets already had one.
- [verified in part, 2026-12-22, dev builds] AC39: Franziska now offers Envoy (her commit `550c764`). Seen with
  her: starting Envoy in the background when closed, reading today's brief, adding a public source
  recorded as hers, opening Envoy at the history, and a removal that waited for the owner's yes in
  Envoy's window. Not seen: a request handed to Envoy's Assistant ("drop the noisy feeds") and her
  report of what it did, so AC39 stays unticked.
- [unverified in the running app] Closing destroys the window, hidden starts create none, and `--quit`: built
  and unit-tested on 2026-12-24, not yet observed.
- [unverified] WhatsApp with a real account; anything against real Gmail; Reddit and X; tray,
  notification and autostart by hand; a real brief the owner judges (AC22); OpenRouter and Ollama live.

## In progress
- Nothing.

## Next steps
1. After the merge: `pnpm app:build` in the main checkout, so that `Envoy.lnk` opens the current build.
2. With Franziska: hand over "drop the noisy feeds" and check her report (the rest of AC39).
3. Owner: the questions below, then the M1 and M2 items in [PLAN.md](PLAN.md).

## Awaiting the owner
- The cost estimate per brief and N5's limit in money (US$0.25 a day) were replaced by a limit on the
  number of stories, and AC27 was withdrawn. The agent did this; the owner has not confirmed it.
- "What did I miss" now lists new stories too, which R31 does not ask for (agent's choice).
- The explanations of the limits in Settings now stand beside the fields (agent's choice).
- The fills made clear or accent tinted beyond the one card the owner named (agent's choice).
- Should Franziska's `action` later offer mail triage (read, star, archive, bin) with read-only off?
- Should Today say so when Deep is empty or the same as Standard?

## Open risks
All open: none is accepted by the owner.
- The Assistant can lower "Days stories are kept" without a question (R33 does not list it); the next run then
  deletes older stories for good. Its entry in the record says so.
- Switching a mail or WhatsApp source off by hand in Sources deletes what was collected from it without saying
  so beforehand; the record says so afterwards.
- The Assistant reads mail and chat text of sources switched on and can change sources, interests, marks,
  filters and settings. Text written for it can cause a wrong change without a question. It shows in the
  record and can be undone as far as its entry says.
- The Assistant can add a source, and a collector then requests that address. It must be in the owner's
  words or the starter list, which does not help against an address pasted from an untrusted place.
- With Franziska's access on (the default), mail and chats of every connected account, also those never
  switched on for Envoy's models, are readable through the connection and reach her model. Any program
  running as this Windows user can read the connection token.
- A free-words filter condition on the Inbox sends mail and chat text to the Judge mail and messages model.
- Nothing bounds what models cost in money; Envoy bounds counts and reports tokens.
- Undo reaches Gmail only for archiving and the bin, right after it, and never WhatsApp; a mail or WhatsApp source switched off loses its collected items
  (collected again only as far as three days reach).
- Window and command line both write `history.db`; covered by a test, not tried with both programs.
- The Claude provider starts one `claude` process per request; judging 300 stories is about 15 starts plus
  mail batches. Run time has hardly been measured.
- A request stopped, given a follow-up and then continued is not protected against repeating earlier calls.
- WhatsApp: the account can be restricted for using an unofficial client; its session keys, the mail
  cache and the databases are unencrypted in the data folder.

## Gotchas
- One instance per build, whatever `ENVOY_HOME` says: with an Envoy running, a start with another data folder
  only reaches that one, and `--quit` ends it. The page last shown is shared between data folders too.
- Futures returned by `MailService` and `DigestService` must stay `Send`; only `cargo check -p envoy` shows
  the error.
- After changing `theme-kit.json` or syncing theme-kit, run `ENVOY_WRITE_SAMPLE=1 cargo test -p envoy sample`.
- `pnpm rust:fmt` only checks; format with `cargo fmt -p <crate>`, then `pnpm format`.
- Same-story merging works on titles: test stories need titles that differ in most words.
- The fake Gmail matches only the plain words of a search.
- `envoy-cli` uses the owner's real data unless `--dev` or `ENVOY_HOME` is given.
- `envoy-whatsapp` and `envoy-digest` must use the same `rusqlite` as `whatsapp-rust`'s storage crate.
- The link test needs the network and is `#[ignore]`: `--features link -- --ignored`.
- The arXiv feed is empty for part of each day.
- The Assistant's answers are shown as plain text, so a model's Markdown marks (`**`) show as written.
- The development model presets are shared with the other applications' development builds.

## Relevant files and records
- Plan: [plans/m3-assistant.md](plans/m3-assistant.md), [PLAN.md](PLAN.md). Specification:
  [SPEC.md](SPEC.md). Architecture: [ARCHITECTURE.md](ARCHITECTURE.md). Security:
  [security.md](security.md). Design: [DESIGN.md](DESIGN.md). History: [history/INDEX.md](history/INDEX.md).
