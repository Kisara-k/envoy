---
id: 2026-12-15-social-sources-through-official-apis
title: Reddit and X only through their official APIs with the owner's keys
date: 2026-12-15
kind: decision
summary: Reddit refuses anonymous reading and X has no free read access, so both collectors use the official APIs with keys the owner supplies; everything else uses feeds and public JSON.
tags: [sources, reddit, x, cost]
decided-by: agent
related: [2026-12-15-fixed-pipeline-with-two-model-steps]
---

# Reddit and X only through their official APIs with the owner's keys

## Context
The owner named Reddit posts and Twitter feeds as sources. Which sources answer without an account was
checked from this machine on 2026-12-15.

## Decision
Reddit is read with an API client of the owner's (client-credentials grant, `oauth.reddit.com`), X with
the owner's bearer token (`GET /2/lists/{id}/tweets` and a user's posts), bounded by a daily limit on
posts read. Both are optional: Envoy works without them. No scraping, no third-party mirrors, no paid
scraping services. Everything else is a feed, the Hacker News search API or Devpost's public JSON.

## Alternatives considered
- Reddit's `.rss` and `.json` addresses without an account: refused (see evidence).
- Mirrors and scrapers for X (Nitter instances, RSSHub's X routes, Apify as used by Horizon): they break
  often, some cost money anyway, and they go around the service's terms.
- Leaving both out: they are where much of the owner's field is discussed, and the collectors are small.

## Evidence
- verified 2026-12-15 with `curl` from this machine: `reddit.com/r/<name>/.rss`, `/top.json` and
  `old.reddit.com` equivalents answered 403, 404 or 429 without credentials; the Hacker News Algolia API,
  `devpost.com/api/hackathons`, and the feeds of OpenAI, Google DeepMind, Hugging Face, arXiv, GitHub
  releases, Simon Willison and TLDR answered without a key. `anthropic.com/rss.xml` and
  `kaggle.com/competitions.atom` answered 404.
- reported: X API pricing is pay per use, US$0.005 per post read, and the list endpoint accepts an
  app-only bearer token (developer.x.com documentation, read 2026-12-15).
- unknown: whether a new personal Reddit API client can still be registered without approval, and whether
  both collectors work against the real services. They have only met stand-in servers (PLAN D12).

## Consequences
- The starter list holds only sources that need no key.
- Pages without a feed (a university branch's events page, a contest calendar) are covered by the
  page-watch source, which reports new text on a page.
