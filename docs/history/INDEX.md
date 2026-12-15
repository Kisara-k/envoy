# History index

One line per record in `records/`, oldest first. Format and rules: [README.md](README.md).
Read this first, then open only the records you need.

<!-- history-index:start -->
- 2026-12-10 | decision | [Cache by history id instead of a local replica](records/2026-12-10-cache-by-history-id.md) - No local mail replica: lists and conversations are fetched on demand and cached by Gmail's per-conversation history id. [tags: sync, cache]
- 2026-12-10 | decision | [Gmail REST API with desktop OAuth](records/2026-12-10-gmail-rest-api-with-desktop-oauth.md) - Mail is reached through the Gmail REST API with desktop OAuth (loopback, PKCE, gmail.modify) under the owner's Cloud project; IMAP rejected. [tags: auth, gmail]
- 2026-12-10 | decision | [Tauri shell over a core crate](records/2026-12-10-tauri-shell-over-core-crate.md) - All mail logic lives in a window-independent Rust core crate; the Tauri 2 and React window is a thin shell, so an MCP server can reuse the core. [tags: architecture, mcp]
- 2026-12-15 | decision | [The mail client becomes the digest app Envoy](records/2026-12-15-mail-client-becomes-digest-app.md) - Mailroom stops being a product of its own: it is renamed Envoy and becomes a personal digest app in which mail is one source; writing mail is dropped. [tags: scope, product]
- 2026-12-15 | decision | [A fixed pipeline with two model steps, not a browsing agent](records/2026-12-15-fixed-pipeline-with-two-model-steps.md) - Envoy collects, merges, judges and composes in fixed code; the model judges batches and writes the brief as JSON, has no tools, and never supplies a link. [tags: architecture, llm, security]
- 2026-12-15 | decision | [Reddit and X only through their official APIs with the owner's keys](records/2026-12-15-social-sources-through-official-apis.md) - Reddit refuses anonymous reading and X has no free read access, so both collectors use the official APIs with keys the owner supplies; everything else uses feeds and public JSON. [tags: sources, reddit, x, cost]
- 2026-12-15 | decision | [WhatsApp through an unofficial linked-device client, read-mostly](records/2026-12-15-whatsapp-as-a-linked-device.md) - The owner's WhatsApp account is joined as a linked device with the whatsapp-rust client inside the app; Envoy stores message text, judges chats only when switched on, and sends only replies the owner types. [tags: whatsapp, sources, security, inbox]
- 2026-12-15 | decision | [Three model engines in Envoy; no shared model service across apps](records/2026-12-15-model-engines-and-no-shared-service.md) - Envoy reaches a model through the owner's Claude Code sign-in by default, or an OpenAI-compatible endpoint (OpenRouter, Ollama), or an Anthropic key; model access stays one small module per app, with Ollama and OpenRouter themselves as the shared services. [tags: models, subscription, openrouter, ollama, shared-services, speech]
<!-- history-index:end -->
