---
paths:
  - "crates/core/**"
  - "src-tauri/src/**"
  - "src/core/api.ts"
  - "src/core/types.ts"
---

# Mail code

- Mail logic belongs in `crates/core` behind `MailService`; `src-tauri` only maps commands onto it.
- `src-tauri/src/commands.rs` and `src/core/api.ts` mirror each other by hand, as do
  `crates/core/src/model.rs` and `src/core/types.ts`. Change both sides together.
- Tokens go only through `SecretStore`: never into the database, logs, error messages or test fixtures.
  Message content never goes into logs or error messages.
- Tests never call Google; use the stand-in server in `crates/core/tests/support/`.
- Futures returned by `MailService` must stay `Send`. Check with `cargo check -p mailroom`, which is
  the only place the error shows.
- Anything that changes what is fetched, stored, shown from a message or opened: update
  `docs/security.md` in the same change.
