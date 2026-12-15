---
id: 2026-12-10-gmail-rest-api-with-desktop-oauth
title: Gmail REST API with desktop OAuth
date: 2026-12-10
kind: decision
summary: Mail is reached through the Gmail REST API with desktop OAuth (loopback, PKCE, gmail.modify) under the owner's Cloud project; IMAP rejected.
tags: [auth, gmail]
decided-by: agent
---

# Gmail REST API with desktop OAuth

## Context
The app must reach several of the owner's Gmail accounts and stay signed in. Google removed plain password
sign-in for mail in 2025, so the choice is between OAuth and app passwords, and between the REST API and IMAP.
The owner asked to "Research the best way to implement and authenticate all the accounts to get emails onto this application"; the choice below came from the agent's research.

## Decision
- Gmail REST API, one OAuth client of type Desktop app for all accounts, one sign-in per account.
- Sign-in in the system browser with a loopback redirect on `127.0.0.1` at a random port and PKCE (S256).
  `access_type=offline` and `prompt=consent` so a refresh token is always returned.
- One scope, `gmail.modify`: it covers reading, labels (read, star, archive), the bin and, later, sending.
  It does not allow permanent deletion or settings changes.
- The owner creates the Cloud project and client once and pastes it into the app. The project is External
  and published (In production, unverified) so refresh tokens do not expire after seven days.
- Refresh tokens and the client live in Windows Credential Manager, access tokens in memory.

## Alternatives considered
- IMAP with app passwords: no Cloud setup, but needs 2-Step Verification, is unavailable with Advanced
  Protection and some organization accounts, is revoked on password change, and Google discourages it.
  Labels, conversations and Gmail search are only emulated.
- IMAP with XOAUTH2: needs the same Cloud project and the broader `https://mail.google.com/` scope.
- Audience "Personal" for the project: no warning screen and no expiry, but only the account that created
  the project can sign in, so it would need one project per Gmail account.
- Shipping a client ID in the repository: the secret of a desktop client is not confidential, but an
  unverified client shared beyond the owner runs into the 100-user cap and ties the app to one project.
- Google's own remote Gmail MCP server or Anthropic's Gmail connector for the AI part: one account at a
  time, and neither gives the window a combined inbox.

## Evidence
All reported, read 2026-12-10:
- developers.google.com/identity/protocols/oauth2/native-app (loopback, PKCE, endpoints).
- support.google.com/cloud/answer/15549945 and /13464323 (testing status expires tokens in 7 days;
  unverified production apps work behind a warning screen, capped at 100 users; personal use is exempt
  from verification).
- developers.google.com/workspace/gmail/api/auth/scopes (`gmail.modify` is restricted).
- knowledge.workspace.google.com/admin/sync/transition-from-less-secure-apps-to-oauth and
  support.google.com/accounts/answer/185833 (password sign-in gone; app password limits).
- verified: the flow itself, against the stand-in server (`cargo test -p mailroom-core --test accounts`).
  Not yet run against Google (SPEC AC12).

## Consequences
- First use needs about ten minutes in the Google Cloud console (README, "Connect Gmail").
- Sign-in shows Google's "unverified app" screen once per account.
- A refresh token stops working after six months without use, on password change, or when access is
  withdrawn; the app then asks for sign-in again for that account only.
- From 2027-02-01 Google limits "external AI agents" on the REST API to Standard tier quotas; check what
  that means before building the MCP server.
