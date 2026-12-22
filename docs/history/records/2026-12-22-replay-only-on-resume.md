---
id: 2026-12-22-replay-only-on-resume
title: An earlier call is withheld only from a resumed request, not from a follow-up
date: 2026-12-22
kind: decision
summary: A follow-up such as "collect again" was skipped as already done; calls now carry the follow-up count, and replay needs the same count.
tags: [assistant, queue]
decided-by: agent
commits: [5382b76]
---

# An earlier call is withheld only from a resumed request, not from a follow-up

## Context
The queue gave a saved result back for any identical changing call of an earlier run, so that a resumed
request repeats nothing. A follow-up runs the same request again, so "collect again" did not collect.

## Decision
Each saved call records how many follow-ups its run knew. A run gets the saved result only of calls made
with the same number. Reason: it keeps the protection for a resume and for an answered question, also
those that follow a follow-up.

## Alternatives considered
- A flag on the run set by `resume`: it would miss the run after an answered question.
- Drop replay and rely on the transcript: a model could repeat a change after an interruption.

## Evidence
Verified: `a_follow_up_repeats_an_earlier_call` in `crates/assist/tests/requests.rs` fails without the
check and passes with it; in the development build "collect again" collected again.

## Consequences
A follow-up that arrives while a request is stopped and then continued is not protected against repeating
the earlier calls; the transcript still tells the model they were done.
