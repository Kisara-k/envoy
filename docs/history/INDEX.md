# History index

One line per record in `records/`, oldest first. Format and rules: [README.md](README.md).
Read this first, then open only the records you need.

<!-- history-index:start -->
- 2026-12-10 | decision | [Cache by history id instead of a local replica](records/2026-12-10-cache-by-history-id.md) - No local mail replica: lists and conversations are fetched on demand and cached by Gmail's per-conversation history id. [tags: sync, cache]
- 2026-12-10 | decision | [Gmail REST API with desktop OAuth](records/2026-12-10-gmail-rest-api-with-desktop-oauth.md) - Mail is reached through the Gmail REST API with desktop OAuth (loopback, PKCE, gmail.modify) under the owner's Cloud project; IMAP rejected. [tags: auth, gmail]
- 2026-12-10 | decision | [Tauri shell over a core crate](records/2026-12-10-tauri-shell-over-core-crate.md) - All mail logic lives in a window-independent Rust core crate; the Tauri 2 and React window is a thin shell, so an MCP server can reuse the core. [tags: architecture, mcp]
<!-- history-index:end -->
