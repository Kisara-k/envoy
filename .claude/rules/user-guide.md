---
paths:
  - "docs/guide/**"
  - "scripts/guide-shots.mjs"
---

# User guide

- Change the guide (`docs/guide/`) and its capture script only when the owner asks for the guide to be
  written or refreshed. A UI change, a renamed label or a new view does not by itself call for it; the
  guide may lag the app until the owner asks.
- On a refresh: update `scripts/guide-shots.mjs` first, run `pnpm guide:shots`, look at the changed
  images, then update the text. The images stay git-ignored.
