# mailroom

Desktop mail client for several Gmail accounts: Tauri 2 shell (`src-tauri`), React front end (`src`), Rust core (`crates/core`).

<!-- Maintainer notes (block comments are not loaded into Claude's context):
     - Always-loaded core budget: 500 estimated tokens (this file, its imports, unconditional
       .claude/rules files). Without a checker, keep this file under about 1,400 characters.
     - Only facts that matter for nearly every task belong here. Path-specific constraints go in
       .claude/rules/<topic>.md with `paths:` frontmatter, procedures in skills, knowledge in docs/.
     - When the first conditional rule exists, add this bullet under "Read on demand":
       - Path-scoped constraints: `.claude/rules/*.md` (each file's `paths:` frontmatter says where it applies). Read the matching file before editing those paths. -->

## Commands
From the repository root; each must work on a clean checkout.
- Install: `pnpm install`
- Run: `pnpm app:dev`; front end on sample data: `pnpm dev`
- Build: `pnpm app:build`
- Format: `pnpm format`, `cargo fmt --all`
- Verify (lint, tests; scope to the change): `pnpm verify`

## Rules
- Requirements and acceptance criteria only in `docs/SPEC.md`, design only in `docs/ARCHITECTURE.md`; link, don't restate.
- Meaningful change: follow `docs/DEVELOPMENT.md` (instruction edits: merge, don't append; budget check before committing). Over 3 substantive files: plan first. Over 3 relevant files or a broad survey: delegate read-only exploration.
- Done means the check ran; report command and result. Label claims verified, reported, proposed or unknown.
- Commit, branch and merge locally without asking. With a remote, push finished, verified work (ordinary pushes only); force, delete or mirror pushes need approval; leave pushed commits intact.
- Record decisions and failed approaches in `docs/history/`. Update `docs/HANDOFF.md` before stopping or clearing context; on resuming, read it and confirm `git status`.

## Read on demand
- `docs/README.md` maps every document, including the plan.
- Path rules: `.claude/rules/*.md`; read the one whose `paths:` match before editing.
