---
id: 2026-12-10-tauri-shell-over-core-crate
title: Tauri shell over a core crate
date: 2026-12-10
kind: decision
summary: All mail logic lives in a window-independent Rust core crate; the Tauri 2 and React window is a thin shell, so an MCP server can reuse the core.
tags: [architecture, mcp]
decided-by: agent
---

# Tauri shell over a core crate

## Context
The owner wants a desktop app now and, later, a way for an AI assistant to work with the same mail through
MCP or otherwise (R11). The sibling apps in this workspace are Tauri 2 with React and Rust.

## Decision
A Cargo workspace: `crates/core` (`mailroom-core`) owns accounts, OAuth, Gmail calls, the cache and message
preparation behind one `MailService` whose inputs and outputs are plain serializable data. `src-tauri` only
maps commands onto it. The front end is React 19 with plain CSS and a small zustand store.
An MCP server becomes a second binary on the same crate, using the official Rust SDK (`rmcp`) over stdio.

## Alternatives considered
- Everything inside `src-tauri`: less ceremony, but an MCP server would have to depend on the window crate
  or duplicate the logic.
- Python service (FastAPI) with a web page: Google's and MCP's Python libraries are the most direct, but
  it means a background server and a browser tab instead of an app, and a second stack beside the siblings.
- Generated TypeScript bindings (tauri-specta, ts-rs): not used by the sibling apps; eleven commands are
  mirrored by hand in `src/core/api.ts`.

## Evidence
- verified: `cargo test -p mailroom-core` builds and passes without the window crate.
- reported: `rmcp` 3.13.0 supports stdio and streamable HTTP (github.com/modelcontextprotocol/rust-sdk,
  crates.io, read 2026-12-10); current MCP revision 2026-07-28.

## Consequences
- Sign-in takes a callback for showing the URL, so a server without a window can print it instead.
- Two processes (window and MCP server) would share the cache database and the credentials; SQLite is in
  WAL mode with a busy timeout, but token refresh by two processes at once is untested.
