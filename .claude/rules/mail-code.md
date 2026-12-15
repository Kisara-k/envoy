---
paths:
  - "crates/mail/**"
  - "crates/digest/**"
  - "crates/whatsapp/**"
  - "crates/cli/**"
  - "src/core/digest-types.ts"
  - "src-tauri/src/**"
  - "src/core/api.ts"
  - "src/core/types.ts"
---

# Mail code

- Mail logic belongs in `crates/mail` behind `MailService`, WhatsApp in `crates/whatsapp` (`Link`,
  `Store`), everything else in `crates/digest` behind `DigestService`; `src-tauri` and `crates/cli` only map commands onto them.
- `src-tauri/src/commands.rs`, `digest_commands.rs` and `whatsapp_commands.rs` mirror `src/core/api.ts` by hand, as do
  `crates/mail/src/model.rs` and `src/core/types.ts`, and `crates/digest/src/model.rs` and
  `src/core/digest-types.ts`. Change both sides together.
- The model gets no tools and never supplies a link: entries name stories by id and links come from
  stored items. Pages are never fetched for items that came from mail or a chat.
- Only `Link::send_text` sends a WhatsApp message, and only with text the owner typed. Never call it
  from the digest library, a schedule or anything a model's answer reaches. Never announce presence or
  send read receipts.
- Tokens go only through `SecretStore`: never into the database, logs, error messages or test fixtures.
  Message content never goes into logs or error messages.
- Tests never call Google, a source or a model; use the stand-ins in `crates/mail/tests/support/` and
  `crates/digest/tests/support/`.
- Futures returned by `MailService` and `DigestService` must stay `Send`. Check with `cargo check -p envoy`, which is
  the only place the error shows.
- Anything that changes what is fetched, stored, shown from a message or opened: update
  `docs/security.md` in the same change.
