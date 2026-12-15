//! One collector per kind of source. Collecting never uses a language model: it fetches, parses
//! and returns what it found. These are the only modules that know a source's wire format.

mod devpost;
mod feed;
mod hn;
mod mail;
mod page;
mod reddit;
mod whatsapp;
mod x;

pub(crate) use mail::DEFAULT_QUERY as MAIL_QUERY;

use envoy_mail::{MailService, SecretStore};
use serde_json::Value;

use crate::error::Result;
use crate::model::{Endpoints, Found, Source, SourceKind};

pub(crate) struct Ctx<'a> {
    /// For APIs.
    pub http: &'a reqwest::Client,
    /// For addresses named by the owner or by a source: limited redirects, no private addresses.
    pub pages: &'a reqwest::Client,
    pub endpoints: &'a Endpoints,
    pub secrets: &'a dyn SecretStore,
    pub mail: &'a MailService,
    pub whatsapp: &'a envoy_whatsapp::Store,
    pub now_ms: i64,
    /// X posts that may still be read today.
    pub x_allowance: u32,
}

#[derive(Default)]
pub(crate) struct Collected {
    pub found: Vec<Found>,
    /// What the collector wants to remember for next time; `None` leaves the state as it is.
    pub state: Option<Value>,
    /// X posts this collection was charged for.
    pub x_posts: u32,
}

impl Collected {
    fn of(found: Vec<Found>) -> Self {
        Self { found, ..Self::default() }
    }
}

pub(crate) async fn collect(ctx: &Ctx<'_>, source: &Source, state: &Value) -> Result<Collected> {
    match source.kind {
        SourceKind::Feed => feed::collect(ctx, source).await.map(Collected::of),
        SourceKind::HackerNews => hn::collect(ctx, source).await.map(Collected::of),
        SourceKind::Devpost => devpost::collect(ctx, source).await.map(Collected::of),
        SourceKind::Reddit => reddit::collect(ctx, source).await.map(Collected::of),
        SourceKind::Page => page::collect(ctx, source, state).await,
        SourceKind::X => x::collect(ctx, source, state).await,
        SourceKind::Mail => mail::collect(ctx, source, state).await,
        SourceKind::WhatsApp => whatsapp::collect(ctx, source, state),
    }
}

/// Items older than this are not taken when a source is first read.
pub(crate) const FRESH_MS: i64 = 7 * 86_400_000;
