---
id: 2026-12-22-user-guide-with-generated-screenshots
title: User guide in docs/guide with screenshots generated, not committed
date: 2026-12-22
kind: decision
summary: The user guide lives in this repository under docs/guide; its screenshots are captured from sample data by pnpm guide:shots and kept out of Git.
tags: [docs, guide, screenshots, tooling]
decided-by: agent
related: [2026-12-15-mail-client-becomes-digest-app]
---

# User guide in docs/guide with screenshots generated, not committed

## Context
On 2026-12-22 the owner asked for a guide folder with screenshots and documents showing a user what
each interface is and how to use it, said the screenshots "should likely be untracked", and asked
whether the guide could be its own repository. The README already serves people and AGENTS.md
serves coding agents; no README or guide skill existed. The front end runs on fixed sample data with
`pnpm dev`, so every view can be reproduced without real accounts. The workspace convention
(DEVELOPMENT.md, Evidence) keeps screenshots out of Git unless they are a committed baseline.

## Decision
- The guide is `docs/guide/`: an index, a view-by-view reference and a task page, linked from the
  README and the documentation map. Install, model and Gmail setup stay in the README and are linked.
- `pnpm guide:shots` (`scripts/guide-shots.mjs`) starts Vite on sample data, drives the installed
  Microsoft Edge with `playwright-core` (no browser download), and writes PNGs to
  `docs/guide/images/`, which is git-ignored. The guide's text stands without the pictures.

## Alternatives considered
- A separate repository or site for the guide: it would drift from the code it describes and has no
  reader yet (no remote, one user). A static site (MkDocs, GitHub Pages) can be built from
  `docs/guide` later without moving it.
- Committing the PNGs: they render on any Git host without a step, but each refresh adds about 2.6 MB
  of binary history and the workspace convention keeps screenshots out. Reconsider when the project
  gets a remote that people browse; Git LFS or a CI-built site are the options then.
- Browser-pane or computer-use screenshots: not saved to disk and not repeatable.
- A small CDP script over Edge without dependencies: custom code where a maintained tool exists.

## Evidence
`pnpm guide:shots` wrote all twelve images on 2026-12-22 (playwright-core 1.66.1, installed Edge);
each was inspected.

## Consequences
- A fresh clone shows the guide without pictures until `pnpm guide:shots` runs.
- Sample data must keep covering every view the guide shows; selectors in the script follow the
  window's labels, so renaming a nav label or button needs the script updated.
