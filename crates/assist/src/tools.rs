//! The Assistant's tools. Every one calls `DigestService` or the record of changes and nothing
//! else. There is no tool for accounts, keys, the WhatsApp link, Gmail or sending.
//!
//! What a tool saves in the request's transcript is not always what the model got: a result that
//! carries stored text is not kept, only which mail and WhatsApp sources it came from.

use std::collections::{BTreeSet, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use agent_kit::models::quote_untrusted;
use agent_kit::{ToolDef, ToolHost, ToolResult};
use envoy_digest::history::{ChangeEntry, ChangeQuery, History};
use envoy_digest::{
    Brief, DigestService, Entry, Item, ItemFilter, Lane, ListName, Mark, NOISY_SHARE, OppStatus, RunStatus, RunWhat,
    Source, SourceKind, ViewFilter,
};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use tokio_util::sync::CancellationToken;

use crate::guard::{self, Verb};
use crate::requests::{Ask, Job, Question, QuestionKind};

const SEARCH_DEFAULT: u64 = 20;
const SEARCH_MOST: u64 = 50;
const CHANGES_SHOWN: usize = 40;
const REQUESTS_SHOWN: usize = 10;
const STORIES_SHOWN: usize = 15;

/// Tools that change something; a call already carried out is not made again after a resume.
pub(crate) const CHANGING: [&str; 12] = [
    "add_source",
    "change_source",
    "set_sources_enabled",
    "remove_sources",
    "set_settings",
    "mark_items",
    "set_importance",
    "set_opportunity_status",
    "set_filter",
    "run_workflow",
    "undo",
    "erase_change",
];

pub(crate) type Progress = Arc<dyn Fn(&RunStatus) + Send + Sync>;

/// Why a run ends before the model says it is done.
pub(crate) enum Halt {
    Ask(Ask),
    Finished { summary: String, answer: Option<String> },
}

/// What one call produced.
pub(crate) struct Out {
    /// For the model.
    pub content: String,
    /// For the transcript, when that must not hold what the model got.
    kept: Option<String>,
    pub is_error: bool,
}

impl Out {
    fn done(value: Value) -> Out {
        Out { content: value.to_string(), kept: None, is_error: false }
    }
}

pub(crate) type Called = Result<Out, String>;

/// One run of one request.
pub(crate) struct Session {
    pub service: Arc<DigestService>,
    pub history: Arc<History>,
    pub job: Job,
    pub progress: Progress,
    /// The model run's own switch: the request's, or a tool that ends the turn.
    pub stop: CancellationToken,
    pub halt: Mutex<Option<Halt>>,
    /// One call at a time.
    pub turn: tokio::sync::Mutex<()>,
}

fn text_of(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> ToolDef {
    ToolDef {
        name: name.into(),
        description: description.into(),
        schema: json!({ "type": "object", "properties": properties, "required": required }),
    }
}

pub(crate) fn definitions() -> Vec<ToolDef> {
    let s = || json!({ "type": "string" });
    let n = || json!({ "type": "integer" });
    let b = || json!({ "type": "boolean" });
    let one = |values: &[&str]| json!({ "type": "string", "enum": values });
    let ids = || json!({ "type": "array", "items": { "type": "integer" } });
    let kinds = || one(&["feed", "hacker_news", "reddit", "x", "devpost", "page"]);
    vec![
        tool(
            "list_sources",
            "Lists the sources, which feeds are noisy, and the starter list of sources not added yet.",
            json!({}),
            &[],
        ),
        tool(
            "add_source",
            "Adds a public source. target must be an address the user wrote or one from the starter list.",
            json!({ "kind": kinds(), "target": s(), "name": s(), "every_min": n(),
                    "lane_hint": one(&["knowledge", "opportunity"]) }),
            &["kind"],
        ),
        tool(
            "try_source",
            "Reads a public source once without keeping anything, to show what it would bring.",
            json!({ "kind": kinds(), "target": s() }),
            &["kind"],
        ),
        tool(
            "change_source",
            "Changes one source. groups is for WhatsApp only; switching it off deletes for good what was collected from WhatsApp.",
            json!({ "id": n(), "name": s(), "target": s(), "every_min": n(), "min_points": n(), "limit": n(),
                    "groups": b() }),
            &["id"],
        ),
        tool(
            "set_sources_enabled",
            "Switches sources on or off. Switching a mail or WhatsApp source off deletes for good what was collected from it. Give every one in one call.",
            json!({ "ids": ids(), "enabled": b() }),
            &["ids", "enabled"],
        ),
        tool(
            "remove_sources",
            "Removes sources and their stories. Undo brings a source back, its stories only for seven days. Only when the user asks to remove or delete. Give every one in one call.",
            json!({ "ids": ids() }),
            &["ids"],
        ),
        tool("get_settings", "Reads the settings, with the user's interest profile.", json!({}), &[]),
        tool(
            "set_settings",
            "Changes the named settings only, for example {\"briefTime\": \"07:00\"}. profile replaces the whole text, so read it first.",
            json!({ "patch": { "type": "object" } }),
            &["patch"],
        ),
        tool(
            "search_items",
            "Finds stored stories, mail and chats, newest first.",
            json!({ "query": s(), "lane": one(&["knowledge", "opportunity", "mail"]), "source_id": n(),
                    "mark": one(&["saved", "dismissed", "more", "less"]), "important_only": b(),
                    "private_only": b(), "relevant_only": b(), "limit": n() }),
            &[],
        ),
        tool("read_item", "Reads one stored item.", json!({ "id": n() }), &["id"]),
        tool("list_briefs", "Lists the latest briefs.", json!({}), &[]),
        tool("read_brief", "Reads one brief.", json!({ "id": n() }), &["id"]),
        tool(
            "what_arrived",
            "What arrived while the user was away: briefs, important messages, new stories, deadlines and failing sources.",
            json!({}),
            &[],
        ),
        tool("get_filters", "Reads the saved filter of each view.", json!({}), &[]),
        tool(
            "set_filter",
            "Sets or clears (filter null) the filter of a view. condition is free words judged item by item; lane and savedOnly are for library, importantOnly for inbox, deadlineWithinDays for opportunities.",
            json!({ "view": one(&["opportunities", "library", "inbox"]),
                    "filter": { "type": ["object", "null"], "properties": {
                        "sourceId": n(), "query": s(), "lane": s(), "savedOnly": b(), "importantOnly": b(),
                        "deadlineWithinDays": n(), "condition": s() } } }),
            &["view", "filter"],
        ),
        tool(
            "mark_items",
            "Marks items.",
            json!({ "ids": ids(), "mark": one(&["none", "saved", "dismissed", "more", "less"]) }),
            &["ids", "mark"],
        ),
        tool(
            "set_importance",
            "Says whether messages matter; null goes back to Envoy's verdict.",
            json!({ "ids": ids(), "important": { "type": ["boolean", "null"] } }),
            &["ids", "important"],
        ),
        tool(
            "set_opportunity_status",
            "Sets the status of opportunities; null clears it. Envoy never applies anywhere.",
            json!({ "ids": ids(), "status": { "type": ["string", "null"] } }),
            &["ids", "status"],
        ),
        tool(
            "run_workflow",
            "Runs Envoy's own work: collect reads the sources and judges what is new; brief also writes today's brief, in place of an earlier one. This cannot be undone.",
            json!({ "what": one(&["collect", "brief"]) }),
            &["what"],
        ),
        tool(
            "recent_changes",
            "Lists the latest recorded changes. undoable says whether one can be undone, undoNote why not or what does not come back.",
            json!({}),
            &[],
        ),
        tool(
            "undo",
            "Undoes one change, or everything a request did. Give change or request.",
            json!({ "change": n(), "request": n() }),
            &[],
        ),
        tool(
            "erase_change",
            "Erases the recorded text of a change for good, so that it can never be undone. Envoy asks the user first.",
            json!({ "change": n() }),
            &["change"],
        ),
        tool(
            "ask_user",
            "Asks the user for something that is missing or unclear. The request waits for the answer.",
            json!({ "question": s(), "kind": one(&["fact", "choice"]),
                    "options": { "type": "array", "items": { "type": "string" } } }),
            &["question", "kind"],
        ),
        tool(
            "finish",
            "Ends the request. summary is one sentence; for a question, answer is the full answer and item_ids the stored items it rests on.",
            json!({ "summary": s(), "answer": s(), "item_ids": ids() }),
            &["summary"],
        ),
    ]
}

fn text_arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args[key].as_str().map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| format!("Give \"{key}\"."))
}

fn id_arg(args: &Value, key: &str) -> Result<i64, String> {
    args[key].as_i64().ok_or_else(|| format!("Give \"{key}\" as a number."))
}

fn ids_arg(args: &Value) -> Result<Vec<i64>, String> {
    let mut ids: Vec<i64> = Vec::new();
    for id in args["ids"].as_array().map(Vec::as_slice).unwrap_or_default().iter().filter_map(Value::as_i64) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    if ids.is_empty() { Err("Give the ids in \"ids\".".into()) } else { Ok(ids) }
}

fn word_arg<T: DeserializeOwned>(args: &Value, key: &str) -> Result<Option<T>, String> {
    match &args[key] {
        Value::Null => Ok(None),
        value => {
            serde_json::from_value(value.clone()).map(Some).map_err(|_| format!("\"{key}\" has no such value: {value}"))
        }
    }
}

fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// The owner's own words on a request: what they typed, and what they answered.
pub(crate) fn owner_words(job: &Job) -> Result<String, String> {
    let request = job.request().map_err(text_of)?;
    let mut words = vec![request.user_words];
    words.extend(request.follow_ups.into_iter().map(|f| f.user_words));
    words.extend(
        request
            .questions
            .into_iter()
            .filter(|q| q.kind != QuestionKind::Approval && q.answered_by == Some(envoy_digest::Origin::Owner))
            .filter_map(|q| q.answer),
    );
    Ok(words.join("\n"))
}

/// The mail and WhatsApp sources whose text a saved step result came from.
pub(crate) fn sources_read(result: &str) -> Vec<i64> {
    let value: Value = serde_json::from_str(result).unwrap_or_default();
    value["messagesFrom"].as_array().map(|a| a.iter().filter_map(Value::as_i64).collect()).unwrap_or_default()
}

fn ids_in(value: &Value, key: &str) -> Vec<i64> {
    value[key].as_array().map(|a| a.iter().filter_map(Value::as_i64).collect()).unwrap_or_default()
}

/// What the owner said no to in this request.
struct Declined(Vec<Value>);

impl Declined {
    fn of(job: &Job) -> Result<Declined, String> {
        let no = |q: &Question| q.kind == QuestionKind::Approval && q.answer.as_deref() == Some("no");
        Ok(Declined(job.request().map_err(text_of)?.questions.into_iter().filter(no).map(|q| q.data).collect()))
    }

    fn source(&self, call: &str, id: i64) -> bool {
        self.0.iter().any(|d| {
            d["call"].as_str() == Some(call) && (ids_in(&d["args"], "ids").contains(&id) || d["args"]["id"] == id)
        })
    }

    fn call(&self, call: &str, args: &Value) -> bool {
        self.0.iter().any(|d| d["call"].as_str() == Some(call) && d["args"] == *args)
    }
}

const DECLINED: &str = "The user said no to this. Do not try it again in this request.";
const ASKED: &str = "This needs the user's yes. They have been asked; stop here.";

/// Sources that undoing changes would remove, switch off (deleting what was collected) or switch on.
#[derive(Default)]
pub(crate) struct Effect {
    pub removed: Vec<Source>,
    pub switched_off: Vec<Source>,
    pub switched_on: Vec<(Source, bool)>,
}

/// What undoing `rows` does to the sources as they are now.
pub(crate) fn effect(rows: &[ChangeEntry], sources: &[Source]) -> Effect {
    let mut out = Effect::default();
    for row in rows.iter().filter(|r| r.undone_by.is_none() && !r.erased && r.target.kind == "source") {
        let Some(source) = sources.iter().find(|s| Some(s.id) == row.target.id.parse().ok()) else { continue };
        let fields = |text: &Option<String>| -> Option<Value> { serde_json::from_str(text.as_deref()?).ok() };
        let (before, after) = (fields(&row.before), fields(&row.after));
        let Some(before) = before else {
            out.removed.push(source.clone());
            continue;
        };
        if !source.kind.is_private() {
            continue;
        }
        let Some(after) = after else { continue };
        let flag = |v: &Value, key: &str| v[key].as_bool().unwrap_or(false);
        let flags = [
            (flag(&before, "enabled"), flag(&after, "enabled"), source.enabled),
            (flag(&before["config"], "groups"), flag(&after["config"], "groups"), source.config.groups),
        ];
        for (was, then, now) in flags {
            // Only a field this change moved, and that is not already back.
            if was == then || was == now {
                continue;
            }
            if was {
                out.switched_on.push((source.clone(), row.origin == envoy_digest::Origin::Owner));
            } else if out.switched_off.iter().all(|s| s.id != source.id) {
                out.switched_off.push(source.clone());
            }
        }
    }
    out
}

fn off_question(sources: &[Source]) -> String {
    let entries = |n: u32| if n == 1 { "1 entry".to_string() } else { format!("{n} entries") };
    let lines: String = sources.iter().map(|s| format!("\n- {} ({})", s.name, entries(s.item_count))).collect();
    format!(
        "Switch off the following and delete what was collected from {}? The collected entries are deleted for good.{lines}",
        if sources.len() == 1 { "it" } else { "them" }
    )
}

fn remove_question(sources: &[Source]) -> String {
    let lines: String = sources.iter().map(|s| format!("\n- {}", s.name)).collect();
    format!(
        "Remove {} and the stories collected from {}? Undo brings the stories back for seven days, after that only the {}.{lines}",
        count(sources.len(), "source"),
        if sources.len() == 1 { "it" } else { "them" },
        if sources.len() == 1 { "source" } else { "sources" }
    )
}

/// The question to put to the owner before `call`, with what is affected, as the queue keeps it.
/// `direct` marks an action asked for outright, which needs no model to carry out.
pub(crate) fn approval(text: String, call: &str, args: &Value, direct: bool) -> Ask {
    Ask {
        kind: QuestionKind::Approval,
        text,
        options: Vec::new(),
        data: json!({ "call": call, "args": args, "direct": direct }),
    }
}

/// The question for a destructive action asked for directly, not through the model.
pub(crate) fn direct_question(
    service: &DigestService,
    history: &History,
    call: &str,
    args: &Value,
) -> Result<Ask, String> {
    let sources = service.list_sources().map_err(text_of)?;
    let chosen = |ids: &[i64]| -> Vec<Source> { sources.iter().filter(|s| ids.contains(&s.id)).cloned().collect() };
    let text = match call {
        "remove_sources" => remove_question(&chosen(&ids_arg(args)?)),
        "set_sources_enabled" if args["enabled"] == false => off_question(&chosen(&ids_arg(args)?)),
        "erase_change" => {
            let change = id_arg(args, "change")?;
            let rows = history.changes(service, &ChangeQuery::default()).map_err(text_of)?;
            let row = rows.iter().find(|r| r.id == change).ok_or("There is no such change.")?;
            format!(
                "Erase the recorded text of this change for good? Neither it nor another change that holds the same \
                 text can be undone afterwards.\n- {}",
                row.what
            )
        }
        _ => return Err("This action needs no approval.".into()),
    };
    Ok(approval(text, call, args, true))
}

impl Session {
    pub(crate) fn halted(&self) -> bool {
        self.halt.lock().unwrap_or_else(PoisonError::into_inner).is_some()
    }

    fn end(&self, why: Halt) {
        self.halt.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert(why);
        self.stop.cancel();
    }

    /// Holds a destructive call back until the owner says yes, and ends the turn.
    fn ask_approval(&self, question: String, call: &str, args: &Value) -> Called {
        self.end(Halt::Ask(approval(question, call, args, false)));
        Err(ASKED.into())
    }

    fn note(&self, line: String) {
        // A note that cannot be saved must not undo a change that was made.
        let _ = self.job.note(&line);
    }

    fn sources(&self) -> Result<Vec<Source>, String> {
        self.service.list_sources().map_err(text_of)
    }

    fn source(&self, id: i64) -> Result<Source, String> {
        self.sources()?.into_iter().find(|s| s.id == id).ok_or_else(|| format!("There is no source {id}."))
    }

    fn words(&self) -> Result<String, String> {
        owner_words(&self.job)
    }

    // Reading.

    /// A result carrying stored text: the model gets it marked as content, the transcript only
    /// which mail and WhatsApp sources it came from.
    fn content(&self, label: &str, value: Value, from: BTreeSet<i64>, extra: &str) -> Out {
        let text = serde_json::to_string_pretty(&value).unwrap_or_default();
        let kept = json!({ "notKept": "Call the tool again to read this.", "messagesFrom": from });
        Out {
            content: format!("{extra}{}", quote_untrusted(label, &text)),
            kept: Some(kept.to_string()),
            is_error: false,
        }
    }

    /// The item, if the model may be given it (R17, R24).
    fn readable(&self, id: i64) -> Result<Item, String> {
        let item = self.service.item(id).map_err(text_of)?.ok_or_else(|| format!("There is no item {id}."))?;
        if item.source_kind.is_private() && !guard::open_sources(&self.sources()?).contains(&item.source_id) {
            return Err("not_for_model: this account is not switched on for Envoy's models.".into());
        }
        Ok(item)
    }

    fn list_sources(&self) -> Called {
        let noise = self.service.source_noise().map_err(text_of)?;
        let sources: Vec<Value> = self
            .sources()?
            .iter()
            .map(|s| {
                let private = s.kind.is_private();
                let mut out = json!({ "id": s.id, "kind": s.kind, "name": s.name, "enabled": s.enabled,
                                      "everyMin": s.every_min, "items": s.item_count, "lastError": s.last_error });
                if !private {
                    out["target"] = json!(s.config.target);
                    if let Some(n) = noise.iter().find(|n| n.source_id == s.id) {
                        out["judged"] = json!(n.judged);
                        out["notWorthShare"] = json!(n.share);
                        out["noisy"] = json!(n.share >= NOISY_SHARE);
                    }
                }
                out
            })
            .collect();
        let starters: Vec<Value> = self
            .service
            .starter_sources()
            .map_err(text_of)?
            .iter()
            .map(|s| json!({ "kind": s.kind, "name": s.name, "target": s.config.target }))
            .collect();
        let note = "\"noisy feeds\" means the sources marked noisy. Mail and WhatsApp are not feeds: they are never marked and are left out. Say so when you act on noisy feeds.\n";
        Ok(self.content("sources", json!({ "sources": sources, "starters": starters }), BTreeSet::new(), note))
    }

    fn brief_entry(e: &Item) -> Value {
        json!({ "id": e.id, "title": e.title, "from": e.source_name, "kind": e.source_kind, "by": e.author,
                "summary": e.summary, "why": e.why, "lane": e.lane, "important": e.important,
                "mark": e.mark, "opportunity": e.opportunity, "status": e.opp_status, "url": e.url,
                "foundMs": e.found_ms })
    }

    fn search_items(&self, args: &Value) -> Called {
        let filter = ItemFilter {
            lane: word_arg::<Lane>(args, "lane")?,
            source_id: args["source_id"].as_i64(),
            mark: word_arg::<Mark>(args, "mark")?,
            query: args["query"].as_str().map(str::to_string),
            relevant_only: args["relevant_only"] == true,
            private_only: args["private_only"] == true,
            important_only: args["important_only"] == true,
            limit: Some(args["limit"].as_u64().unwrap_or(SEARCH_DEFAULT).clamp(1, SEARCH_MOST) as u32),
            offset: None,
        };
        let open = guard::open_sources(&self.sources()?);
        let (mut found, mut from, mut withheld) = (Vec::new(), BTreeSet::new(), 0);
        for item in self.service.list_items(&filter).map_err(text_of)? {
            if item.source_kind.is_private() {
                if !open.contains(&item.source_id) {
                    withheld += 1;
                    continue;
                }
                from.insert(item.source_id);
            }
            found.push(Self::brief_entry(&item));
        }
        let note = match withheld {
            0 => String::new(),
            n => format!("{n} left out as not_for_model: their account is not switched on.\n"),
        };
        Ok(self.content("stored items", json!(found), from, &note))
    }

    fn read_item(&self, args: &Value) -> Called {
        let item = self.readable(id_arg(args, "id")?)?;
        let from = item.source_kind.is_private().then_some(item.source_id).into_iter().collect();
        let mut out = Self::brief_entry(&item);
        out["text"] = json!(item.excerpt);
        Ok(self.content("a stored item", out, from, ""))
    }

    /// A brief as the model may see it. Its words were written from the stories, so an entry whose
    /// story cannot be read, and then the headline, are left out.
    fn brief_view(&self, brief: &Brief, open: &HashSet<i64>, from: &mut BTreeSet<i64>) -> Value {
        let mut withheld = 0;
        let mut section = |entries: &[Entry]| -> Vec<Value> {
            entries
                .iter()
                .filter_map(|e| match &e.item {
                    Some(i) if !i.source_kind.is_private() || open.contains(&i.source_id) => {
                        if i.source_kind.is_private() {
                            from.insert(i.source_id);
                        }
                        Some(json!({ "id": e.item_id, "title": e.title, "blurb": e.blurb, "why": e.why,
                                     "from": e.source_name, "url": e.url }))
                    }
                    _ => {
                        withheld += 1;
                        None
                    }
                })
                .collect()
        };
        let (knowledge, opportunities, mail) =
            (section(&brief.knowledge), section(&brief.opportunities), section(&brief.mail));
        let headline = (withheld == 0).then_some(&brief.headline);
        json!({ "id": brief.id, "day": brief.day, "headline": headline, "knowledge": knowledge,
                "opportunities": opportunities, "mail": mail, "leftOut": withheld })
    }

    fn list_briefs(&self) -> Called {
        let open = guard::open_sources(&self.sources()?);
        let mut from = BTreeSet::new();
        let mut out = Vec::new();
        for brief in self.service.list_briefs().map_err(text_of)?.into_iter().take(14) {
            let full = self.service.get_brief(brief.id).map_err(text_of)?;
            let view = self.brief_view(&full, &open, &mut from);
            out.push(json!({ "id": brief.id, "day": brief.day, "headline": view["headline"] }));
        }
        Ok(self.content("briefs", json!(out), from, ""))
    }

    fn read_brief(&self, args: &Value) -> Called {
        let brief = self.service.get_brief(id_arg(args, "id")?).map_err(text_of)?;
        let mut from = BTreeSet::new();
        let view = self.brief_view(&brief, &guard::open_sources(&self.sources()?), &mut from);
        Ok(self.content("a brief", view, from, ""))
    }

    fn what_arrived(&self) -> Called {
        let arrived = self.service.arrived_since(None).map_err(text_of)?;
        let open = guard::open_sources(&self.sources()?);
        let mut from = BTreeSet::new();
        let mut briefs = Vec::new();
        for brief in &arrived.briefs {
            let full = self.service.get_brief(brief.id).map_err(text_of)?;
            briefs.push(self.brief_view(&full, &open, &mut from));
        }
        let mut items = |list: &[Item]| -> Vec<Value> {
            list.iter()
                .filter(|i| !i.source_kind.is_private() || open.contains(&i.source_id))
                .map(|i| {
                    if i.source_kind.is_private() {
                        from.insert(i.source_id);
                    }
                    Self::brief_entry(i)
                })
                .collect()
        };
        let (important, deadlines) = (items(&arrived.important), items(&arrived.deadlines));
        let stories = items(&arrived.stories[..arrived.stories.len().min(STORIES_SHOWN)]);
        let failing: Vec<Value> =
            arrived.failing.iter().map(|s| json!({ "id": s.id, "name": s.name, "error": s.last_error })).collect();
        let out = json!({ "sinceMs": arrived.since_ms, "briefs": briefs, "important": important,
                          "stories": stories, "storiesFound": arrived.stories.len(),
                          "deadlines": deadlines, "failing": failing });
        Ok(self.content("what arrived", out, from, ""))
    }

    fn get_filters(&self) -> Called {
        let mut out = Map::new();
        for name in [ListName::Opportunities, ListName::Library, ListName::Inbox] {
            out.insert(name.as_str().into(), json!(self.service.view_filter(name).map_err(text_of)?));
        }
        Ok(Out::done(Value::Object(out)))
    }

    fn recent_changes(&self) -> Called {
        let rows = self
            .history
            .changes(&self.service, &ChangeQuery { limit: Some(CHANGES_SHOWN), ..ChangeQuery::default() })
            .map_err(text_of)?;
        let open = guard::open_sources(&self.sources()?);
        // The texts before and after stay out: the record is not knowledge for a model (R32).
        let changes: Vec<Value> = rows
            .iter()
            .map(|r| {
                let hidden = r.target.kind == "item"
                    && !r
                        .target
                        .id
                        .parse()
                        .ok()
                        .and_then(|id| self.service.item(id).ok().flatten())
                        .is_some_and(|i| !i.source_kind.is_private() || open.contains(&i.source_id));
                let what = if hidden { "Changed a stored item" } else { r.what.as_str() };
                json!({ "change": r.id, "request": r.request, "at": r.at, "by": r.origin, "what": what,
                        "undone": r.undone_by.is_some(), "undoable": r.undoable, "undoNote": r.undo_note })
            })
            .collect();
        let requests: Vec<Value> = self
            .history
            .requests(REQUESTS_SHOWN)
            .map_err(text_of)?
            .into_iter()
            .map(|r| json!({ "request": r.id, "by": r.origin, "asked": r.label, "changes": r.changes, "undone": r.undone }))
            .collect();
        Ok(self.content(
            "the record of changes",
            json!({ "requests": requests, "changes": changes }),
            BTreeSet::new(),
            "",
        ))
    }

    async fn try_source(&self, args: &Value) -> Called {
        let source = self.new_source(args)?;
        let trial = self.service.try_source(&source).await.map_err(text_of)?;
        Ok(self.content("a trial", json!(trial), BTreeSet::new(), ""))
    }

    // Sources.

    /// A public source from the arguments, at an address the Assistant may use.
    fn new_source(&self, args: &Value) -> Result<Source, String> {
        let kind: SourceKind = word_arg(args, "kind")?.ok_or("Give \"kind\".")?;
        if kind.is_private() {
            return Err("Accounts and the WhatsApp link are the user's to add in Envoy.".into());
        }
        let target = args["target"].as_str().unwrap_or_default().trim();
        self.check_address(kind, target)?;
        let mut source: Source = serde_json::from_value(json!({ "kind": kind, "name": "" })).map_err(text_of)?;
        source.name = args["name"].as_str().unwrap_or_default().to_string();
        source.config.target = target.to_string();
        source.lane_hint = word_arg(args, "lane_hint")?;
        if let Some(every) = args["every_min"].as_u64() {
            source.every_min = every.min(10_080) as u32;
        }
        Ok(source)
    }

    fn check_address(&self, kind: SourceKind, target: &str) -> Result<(), String> {
        let starters = self.service.starter_sources().map_err(text_of)?;
        if guard::address_allowed(&self.words()?, kind, target, &starters) {
            return Ok(());
        }
        Err(format!(
            "not_allowed: {target} is not written in the user's own words and is not in the starter list. Do not use it; name it in your answer so that they can ask for it."
        ))
    }

    fn add_source(&self, args: &Value) -> Called {
        let source = self.new_source(args)?;
        let same = |s: &&Source| s.kind == source.kind && s.config.target == source.config.target;
        if let Some(there) = self.sources()?.iter().find(same) {
            return Ok(Out::done(json!({ "alreadyThere": there.id, "enabled": there.enabled })));
        }
        let saved = self.service.save_source(&source, self.job.change_ctx()).map_err(text_of)?;
        self.note(format!("Added the source {}", saved.name));
        Ok(Out::done(json!({ "added": saved.id })))
    }

    fn change_source(&self, args: &Value, approved: bool) -> Called {
        let old = self.source(id_arg(args, "id")?)?;
        let mut next = old.clone();
        if let Some(name) = args["name"].as_str() {
            next.name = name.to_string();
        }
        if let Some(target) = args["target"].as_str().map(str::trim)
            && target != old.config.target
        {
            if old.kind.is_private() {
                return Err("not_allowed: the account behind a source is the user's to change.".into());
            }
            self.check_address(old.kind, target)?;
            next.config.target = target.to_string();
        }
        if let Some(every) = args["every_min"].as_u64() {
            next.every_min = every.min(10_080) as u32;
        }
        let number = |key: &str| args[key].as_u64().map(|n| n.min(u64::from(u32::MAX)) as u32);
        next.config.min_points = number("min_points").or(next.config.min_points);
        next.config.limit = number("limit").or(next.config.limit);
        if let Some(groups) = args["groups"].as_bool()
            && groups != old.config.groups
        {
            let words = self.words()?;
            if old.kind != SourceKind::WhatsApp {
                return Err("Only WhatsApp has groups.".into());
            }
            if groups && !words.to_lowercase().contains("group") {
                return Err("not_allowed: reading group chats is switched on only when the user asks for it.".into());
            }
            // Leaving groups out again deletes what was collected, as switching off does.
            if !groups && !approved && !guard::asked_for(&words, &old, Verb::SwitchOff) {
                if Declined::of(&self.job)?.source("change_source", old.id) {
                    return Err(DECLINED.into());
                }
                return self.ask_approval(off_question(std::slice::from_ref(&old)), "change_source", args);
            }
            next.config.groups = groups;
        }
        self.service.save_source(&next, self.job.change_ctx()).map_err(text_of)?;
        self.note(format!("Changed the source {}", next.name));
        Ok(Out::done(json!({ "changed": next.id })))
    }

    fn set_sources_enabled(&self, args: &Value, approved: bool) -> Called {
        let ids = ids_arg(args)?;
        let enabled = args["enabled"].as_bool().ok_or("Give \"enabled\" as true or false.")?;
        let words = self.words()?;
        let declined = Declined::of(&self.job)?;
        let (mut now, mut ask, mut refused) = (Vec::new(), Vec::new(), Vec::new());
        for id in ids {
            let source = self.source(id)?;
            if source.enabled == enabled {
                continue;
            }
            if !source.kind.is_private() {
                now.push(source);
            } else if enabled {
                match guard::may_switch_on(&words, &source) {
                    true => now.push(source),
                    false => refused.push(format!(
                        "not_allowed: {} is read by models only when the user asks to switch it on.",
                        source.name
                    )),
                }
            } else if approved || guard::asked_for(&words, &source, Verb::SwitchOff) {
                now.push(source);
            } else if declined.source("set_sources_enabled", source.id) {
                refused.push(format!("{}: {DECLINED}", source.name));
            } else {
                ask.push(source);
            }
        }
        let ctx = self.job.change_ctx();
        let mut switched = Vec::new();
        for mut source in now {
            source.enabled = enabled;
            self.service.save_source(&source, ctx).map_err(text_of)?;
            switched.push(source.id);
        }
        if !switched.is_empty() {
            let way = if enabled { "on" } else { "off" };
            self.note(format!("Switched {way} {}", count(switched.len(), "source")));
        }
        let mut result = json!({ "switched": switched, "enabled": enabled });
        if !ask.is_empty() {
            let held: Vec<i64> = ask.iter().map(|s| s.id).collect();
            let call = json!({ "ids": held, "enabled": false });
            self.end(Halt::Ask(approval(off_question(&ask), "set_sources_enabled", &call, false)));
            refused.push(ASKED.into());
        }
        let is_error = !refused.is_empty();
        if is_error {
            result["refused"] = json!(refused);
        }
        Ok(Out { content: result.to_string(), kept: None, is_error })
    }

    /// The sources this request has removed so far.
    fn removed_before(&self) -> Result<HashSet<i64>, String> {
        let request = self.job.request().map_err(text_of)?;
        Ok(request
            .steps
            .iter()
            .filter_map(|s| serde_json::from_str::<Value>(s.result.as_deref()?).ok())
            .flat_map(|v| ids_in(&v, "removed"))
            .collect())
    }

    /// Whether removing `sources` in this request needs the owner's yes (R33).
    fn removal_asks(&self, sources: &[Source]) -> Result<bool, String> {
        let words = self.words()?;
        let total = self.removed_before()?.len() + sources.len();
        Ok(total > guard::REMOVE_FREELY && !sources.iter().all(|s| guard::asked_for(&words, s, Verb::Remove)))
    }

    fn remove_sources(&self, args: &Value, approved: bool) -> Called {
        let there = self.sources()?;
        let sources: Vec<Source> =
            ids_arg(args)?.iter().filter_map(|id| there.iter().find(|s| s.id == *id).cloned()).collect();
        if sources.is_empty() {
            return Err("None of these sources exist.".into());
        }
        if let Some(private) = sources.iter().find(|s| s.kind.is_private()) {
            return Err(format!(
                "not_allowed: {} goes away when the user removes its account. It can be switched off.",
                private.name
            ));
        }
        if !approved && self.removal_asks(&sources)? {
            let declined = Declined::of(&self.job)?;
            if sources.iter().any(|s| declined.source("remove_sources", s.id)) {
                return Err(DECLINED.into());
            }
            return self.ask_approval(remove_question(&sources), "remove_sources", args);
        }
        let mut removed = Vec::new();
        for source in &sources {
            self.service.delete_source(source.id, self.job.change_ctx()).map_err(text_of)?;
            removed.push(source.id);
        }
        self.note(format!("Removed {}", count(removed.len(), "source")));
        Ok(Out::done(json!({ "removed": removed })))
    }

    // Settings, marks and filters.

    fn get_settings(&self) -> Called {
        Ok(Out::done(json!(self.service.settings().map_err(text_of)?)))
    }

    fn set_settings(&self, args: &Value) -> Called {
        let mut patch = args["patch"].as_object().filter(|p| !p.is_empty()).ok_or("Give \"patch\".")?.clone();
        let now = self.service.settings().map_err(text_of)?;
        if now.read_only && patch.get("readOnly").is_some_and(|v| v != true) {
            return Err("not_allowed: only the user can switch read-only mode off, in Envoy.".into());
        }
        if patch.get("franziskaAccess").is_some_and(|v| v.as_bool() != Some(now.franziska_access)) {
            return Err("not_allowed: only the user can change whether Franziska may connect.".into());
        }
        if let Some(time) = patch.get("briefTime") {
            let time = time
                .as_str()
                .and_then(|t| chrono::NaiveTime::parse_from_str(t, "%H:%M").ok())
                .ok_or("briefTime is a time of day as HH:MM.")?;
            patch.insert("briefTime".into(), json!(time.format("%H:%M").to_string()));
        }
        if patch.get("profile").is_some_and(|p| p.as_str() != Some(now.profile.as_str()))
            && self.read_messages()?
            && !guard::speaks_of_interests(&self.words()?)
        {
            return Err("not_allowed: this request read messages and the user did not speak of their interests, so the profile stays. Mention the suggestion in your answer instead.".into());
        }
        self.service.set_settings(&patch, self.job.change_ctx()).map_err(text_of)?;
        let names: Vec<&String> = patch.keys().collect();
        self.note(format!("Changed settings: {}", names.iter().map(|n| n.as_str()).collect::<Vec<_>>().join(", ")));
        Ok(Out::done(json!({ "changed": names })))
    }

    /// Whether mail or chat text was given to the model in this request.
    fn read_messages(&self) -> Result<bool, String> {
        let request = self.job.request().map_err(text_of)?;
        Ok(request.steps.iter().filter_map(|s| s.result.as_deref()).any(|r| !sources_read(r).is_empty()))
    }

    fn each_item(&self, args: &Value, done: &str, change: impl Fn(i64) -> envoy_digest::Result<()>) -> Called {
        let ids = ids_arg(args)?;
        // All are looked up first, so that a wrong id changes nothing.
        for id in &ids {
            self.service.item(*id).map_err(text_of)?.ok_or_else(|| format!("There is no item {id}."))?;
        }
        // Several items are one request in the record, which the job's context already names.
        for id in &ids {
            change(*id).map_err(text_of)?;
        }
        self.note(format!("{done} {}", count(ids.len(), "item")));
        Ok(Out::done(json!({ "changed": ids })))
    }

    fn set_filter(&self, args: &Value) -> Called {
        let name: ListName = word_arg(args, "view")?.ok_or("Give \"view\".")?;
        let filter = match &args["filter"] {
            Value::Null => None,
            Value::Object(fields) => {
                let known =
                    ["sourceId", "query", "lane", "savedOnly", "importantOnly", "deadlineWithinDays", "condition"];
                if let Some(other) = fields.keys().find(|k| !known.contains(&k.as_str())) {
                    return Err(format!("A filter has no field {other}."));
                }
                Some(word_arg::<ViewFilter>(args, "filter")?.unwrap_or_default())
            }
            _ => return Err("Give \"filter\" as an object or null.".into()),
        };
        let saved = self.service.set_view(name, filter.as_ref(), self.job.change_ctx()).map_err(text_of)?;
        let done = if saved.is_some() { "Filtered" } else { "Cleared the filter of" };
        self.note(format!("{done} the {} view", name.as_str()));
        Ok(Out::done(json!({ "view": name, "filter": saved })))
    }

    // Workflows and the record.

    async fn run_workflow(&self, args: &Value) -> Called {
        let what = match text_arg(args, "what")? {
            "collect" => RunWhat::Collect,
            "brief" => RunWhat::Brief,
            _ => return Err("Run \"collect\" or \"brief\".".into()),
        };
        self.note(match what {
            RunWhat::Brief => "Writing the brief".into(),
            _ => "Collecting and judging".into(),
        });
        let progress = self.progress.clone();
        let report = self.service.run(what, &move |status: &RunStatus| progress(status)).await.map_err(text_of)?;
        Ok(Out::done(json!({ "sourcesRead": report.sources_read, "newItems": report.new_items,
                             "judged": report.judged, "briefMade": report.brief_made, "note": report.note,
                             "errors": report.errors })))
    }

    fn undo(&self, args: &Value, approved: bool) -> Called {
        let (change, request) = (args["change"].as_i64(), args["request"].as_i64());
        let all =
            self.history.changes(&self.service, &ChangeQuery { request, ..ChangeQuery::default() }).map_err(text_of)?;
        let rows: Vec<ChangeEntry> = match (change, request) {
            (Some(id), None) => all.into_iter().filter(|r| r.id == id).collect(),
            (None, Some(_)) => all,
            _ => return Err("Give either \"change\" or \"request\".".into()),
        };
        if rows.is_empty() {
            return Err("There is no such change.".into());
        }
        let effect = effect(&rows, &self.sources()?);
        let words = self.words()?;
        for (source, by_owner) in &effect.switched_on {
            // Putting back what Envoy switched off restores the owner's own choice.
            if *by_owner && !guard::may_switch_on(&words, source) {
                return Err(format!(
                    "not_allowed: undoing this switches {} back on, which only the user can ask for.",
                    source.name
                ));
            }
        }
        if !approved {
            let declined = Declined::of(&self.job)?;
            let off: Vec<Source> =
                effect.switched_off.iter().filter(|s| !guard::asked_for(&words, s, Verb::SwitchOff)).cloned().collect();
            let removes = !effect.removed.is_empty() && self.removal_asks(&effect.removed)?;
            if !off.is_empty() || removes {
                if declined.call("undo", args) {
                    return Err(DECLINED.into());
                }
                let mut question = String::new();
                if !off.is_empty() {
                    question.push_str(&off_question(&off));
                }
                if removes {
                    question.push_str(&format!("\n{}", remove_question(&effect.removed)));
                }
                return self.ask_approval(question.trim().to_string(), "undo", args);
            }
        }
        let origin = self.job.change_ctx().origin;
        let done = match (change, request) {
            (Some(id), _) => self.history.undo_change(&self.service, origin, id),
            (None, request) => self.history.undo_request(&self.service, origin, request.unwrap_or_default()),
        }
        .map_err(text_of)?;
        self.note(format!("Undid {}", count(done.undone.len(), "change")));
        let removed: Vec<i64> = effect.removed.iter().map(|s| s.id).collect();
        Ok(Out::done(json!({
            "undone": done.undone,
            "removed": removed,
            "changedSince": done.conflicts.len(),
            "couldNot": done.failed,
            "notes": done.notes,
        })))
    }

    fn erase_change(&self, args: &Value, approved: bool) -> Called {
        let change = id_arg(args, "change")?;
        if !approved {
            if Declined::of(&self.job)?.call("erase_change", args) {
                return Err(DECLINED.into());
            }
            let ask = direct_question(&self.service, &self.history, "erase_change", args)?;
            return self.ask_approval(ask.text, "erase_change", args);
        }
        self.history.erase(change, true).map_err(text_of)?;
        self.note("Erased a recorded change".into());
        Ok(Out::done(json!({ "erased": change })))
    }

    // The turn.

    fn ask_user(&self, args: &Value) -> Called {
        let question = text_arg(args, "question")?.to_string();
        let kind = if args["kind"] == "choice" { QuestionKind::Choice } else { QuestionKind::Fact };
        let options = args["options"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default();
        self.end(Halt::Ask(Ask { kind, text: question, options, data: Value::Null }));
        Ok(Out::done(json!({ "waiting": "The user has been asked. Stop here." })))
    }

    /// The addresses Envoy itself vouches for: stored items named, sources and the starter list.
    fn known_addresses(&self, items: &[Item]) -> Result<Vec<String>, String> {
        let mut known: Vec<String> =
            items.iter().flat_map(|i| i.url.iter().chain(i.discussion.iter()).cloned()).collect();
        known.extend(self.sources()?.into_iter().map(|s| s.config.target));
        known.extend(self.service.starter_sources().map_err(text_of)?.into_iter().map(|s| s.config.target));
        Ok(known)
    }

    /// The model's words with its own links taken out, and the stored items it names with theirs.
    pub(crate) fn reply(
        &self,
        summary: &str,
        answer: Option<&str>,
        ids: &[i64],
    ) -> Result<(String, Option<String>), String> {
        let mut items: Vec<Item> = Vec::new();
        for id in ids {
            if let Ok(item) = self.readable(*id)
                && items.iter().all(|i| i.id != item.id)
            {
                items.push(item);
            }
        }
        let known = self.known_addresses(&items)?;
        let words = self.words()?;
        let summary = guard::unlinked(summary, &known, &words);
        let answer = answer.map(str::trim).filter(|a| !a.is_empty()).map(|a| {
            let mut out = guard::unlinked(a, &known, &words);
            if !items.is_empty() {
                out.push_str("\n\nBased on:");
                for item in &items {
                    out.push_str(&format!("\n- {} ({})", item.title, item.source_name));
                    if let Some(url) = &item.url {
                        out.push_str(&format!(" {url}"));
                    }
                }
            }
            out
        });
        Ok((summary, answer))
    }

    fn finish(&self, args: &Value) -> Called {
        let ids = ids_in(args, "item_ids");
        let (summary, answer) = self.reply(text_arg(args, "summary")?, args["answer"].as_str(), &ids)?;
        self.end(Halt::Finished { summary, answer });
        Ok(Out::done(json!({ "finished": true })))
    }

    /// Carries out one call. `approved` is the owner's yes to exactly this call.
    pub(crate) async fn execute(&self, name: &str, args: &Value, approved: bool) -> Called {
        let ctx = self.job.change_ctx();
        match name {
            "list_sources" => self.list_sources(),
            "add_source" => self.add_source(args),
            "try_source" => self.try_source(args).await,
            "change_source" => self.change_source(args, approved),
            "set_sources_enabled" => self.set_sources_enabled(args, approved),
            "remove_sources" => self.remove_sources(args, approved),
            "get_settings" => self.get_settings(),
            "set_settings" => self.set_settings(args),
            "search_items" => self.search_items(args),
            "read_item" => self.read_item(args),
            "list_briefs" => self.list_briefs(),
            "read_brief" => self.read_brief(args),
            "what_arrived" => self.what_arrived(),
            "get_filters" => self.get_filters(),
            "set_filter" => self.set_filter(args),
            "mark_items" => {
                let mark: Mark = word_arg(args, "mark")?.ok_or("Give \"mark\".")?;
                self.each_item(args, "Marked", |id| self.service.mark_item(id, mark, ctx))
            }
            "set_importance" => {
                let important = args["important"].as_bool();
                self.each_item(args, "Set the importance of", |id| self.service.set_important(id, important, ctx))
            }
            "set_opportunity_status" => {
                let status: Option<OppStatus> = word_arg(args, "status")?;
                self.each_item(args, "Set the status of", |id| self.service.set_opportunity_status(id, status, ctx))
            }
            "run_workflow" => self.run_workflow(args).await,
            "recent_changes" => self.recent_changes(),
            "undo" => self.undo(args, approved),
            "erase_change" => self.erase_change(args, approved),
            "ask_user" => self.ask_user(args),
            "finish" => self.finish(args),
            other => Err(format!("There is no tool {other}.")),
        }
    }

    /// Runs a call with its place in the transcript.
    pub(crate) async fn record(
        &self,
        step_name: &str,
        step_args: &Value,
        call: &str,
        args: &Value,
        approved: bool,
    ) -> ToolResult {
        let step = match self.job.begin_step(step_name, step_args) {
            Ok(step) => step,
            // What cannot be recorded is not done.
            Err(e) => return ToolResult::error(e.to_string()),
        };
        let out = self.execute(call, args, approved).await.unwrap_or_else(|message| Out {
            content: message,
            kept: None,
            is_error: true,
        });
        // A transcript that cannot be saved leaves the call marked as interrupted.
        let _ = self.job.end_step(step, out.kept.as_deref().unwrap_or(&out.content), out.is_error);
        ToolResult { content: out.content, is_error: out.is_error, images: Vec::new() }
    }
}

#[async_trait::async_trait]
impl ToolHost for Session {
    fn tools(&self) -> Vec<ToolDef> {
        definitions()
    }

    async fn call(&self, name: &str, args: Value) -> ToolResult {
        let _turn = self.turn.lock().await;
        if self.halted() || self.job.cancel().is_cancelled() {
            return ToolResult::error("The turn has ended. No more calls are carried out.");
        }
        // Ending the turn is not a step: the queue keeps the question and the answer itself.
        if matches!(name, "ask_user" | "finish") {
            return match self.execute(name, &args, false).await {
                Ok(out) => ToolResult::ok(out.content),
                Err(message) => ToolResult::error(message),
            };
        }
        if CHANGING.contains(&name)
            && let Some(result) = self.job.replay(name, &args)
        {
            return ToolResult::ok(format!(
                "Already done earlier in this request, not repeated. Its result was: {result}"
            ));
        }
        self.record(name, &args, name, &args, false).await
    }
}
