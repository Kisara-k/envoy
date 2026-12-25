use serde::{Deserialize, Serialize};

use crate::ai::{Resolved, Usage as ModelUsage};

/// Where the outside services live. Tests point these at stand-in servers.
#[derive(Debug, Clone)]
pub struct Endpoints {
    pub hacker_news: String,
    pub reddit_auth: String,
    pub reddit_api: String,
    pub x_api: String,
    pub devpost: String,
    /// Tests fetch from 127.0.0.1; real runs never fetch local or private addresses.
    pub allow_local: bool,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            hacker_news: "https://hn.algolia.com".into(),
            reddit_auth: "https://www.reddit.com".into(),
            reddit_api: "https://oauth.reddit.com".into(),
            x_api: "https://api.x.com".into(),
            devpost: "https://devpost.com".into(),
            allow_local: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    Feed,
    HackerNews,
    Reddit,
    X,
    Devpost,
    Page,
    Mail,
    #[serde(rename = "whatsapp")]
    WhatsApp,
}

impl SourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            SourceKind::Feed => "feed",
            SourceKind::HackerNews => "hacker_news",
            SourceKind::Reddit => "reddit",
            SourceKind::X => "x",
            SourceKind::Devpost => "devpost",
            SourceKind::Page => "page",
            SourceKind::Mail => "mail",
            SourceKind::WhatsApp => "whatsapp",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "feed" => SourceKind::Feed,
            "hacker_news" => SourceKind::HackerNews,
            "reddit" => SourceKind::Reddit,
            "x" => SourceKind::X,
            "devpost" => SourceKind::Devpost,
            "page" => SourceKind::Page,
            "mail" => SourceKind::Mail,
            "whatsapp" => SourceKind::WhatsApp,
            _ => return None,
        })
    }

    /// The owner's own correspondence: given to the model only when switched on, never merged
    /// with public stories, and its links are never fetched.
    pub fn is_private(self) -> bool {
        matches!(self, SourceKind::Mail | SourceKind::WhatsApp)
    }
}

/// What a story is to the owner. `None` means not worth their attention.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Lane {
    Knowledge,
    Opportunity,
    Mail,
    None,
}

impl Lane {
    pub fn as_str(self) -> &'static str {
        match self {
            Lane::Knowledge => "knowledge",
            Lane::Opportunity => "opportunity",
            Lane::Mail => "mail",
            Lane::None => "none",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "knowledge" => Lane::Knowledge,
            "opportunity" => Lane::Opportunity,
            "mail" => Lane::Mail,
            "none" => Lane::None,
            _ => return None,
        })
    }
}

/// What a source reads. `target` means, by kind: feed or page address, subreddit name, `list:<id>`
/// or `@user` on X, an optional search text for Hacker News and Devpost, the account id for mail.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SourceConfig {
    #[serde(default)]
    pub target: String,
    /// Hacker News and Reddit: skip stories below this many points.
    #[serde(default)]
    pub min_points: Option<u32>,
    /// Most items taken per collection.
    #[serde(default)]
    pub limit: Option<u32>,
    /// Mail: the Gmail search that selects what is read.
    #[serde(default)]
    pub query: Option<String>,
    /// WhatsApp: also read group chats.
    #[serde(default)]
    pub groups: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    /// 0 for a source that is not stored yet.
    #[serde(default)]
    pub id: i64,
    pub kind: SourceKind,
    pub name: String,
    #[serde(default)]
    pub config: SourceConfig,
    /// Set when everything from this source belongs to one lane (an opportunity site).
    #[serde(default)]
    pub lane_hint: Option<Lane>,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Minutes between collections of this source.
    #[serde(default = "default_every")]
    pub every_min: u32,
    #[serde(default)]
    pub last_run_ms: Option<i64>,
    #[serde(default)]
    pub last_ok_ms: Option<i64>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub item_count: u32,
}

fn yes() -> bool {
    true
}

fn default_every() -> u32 {
    180
}

/// One thing a collector found, before it is stored.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    /// Stable within the source: the same thing found twice has the same id.
    pub external_id: String,
    pub url: Option<String>,
    pub title: String,
    pub author: String,
    /// Plain text.
    pub text: String,
    pub published_ms: Option<i64>,
    /// Source-specific extras: points, comments, discussion link, mail reference, opportunity facts.
    pub extra: serde_json::Value,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    #[default]
    None,
    Saved,
    Dismissed,
    More,
    Less,
}

impl Mark {
    pub fn as_str(self) -> &'static str {
        match self {
            Mark::None => "none",
            Mark::Saved => "saved",
            Mark::Dismissed => "dismissed",
            Mark::More => "more",
            Mark::Less => "less",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "saved" => Mark::Saved,
            "dismissed" => Mark::Dismissed,
            "more" => Mark::More,
            "less" => Mark::Less,
            _ => Mark::None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OppStatus {
    Interested,
    Applied,
    Dismissed,
}

impl OppStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            OppStatus::Interested => "interested",
            OppStatus::Applied => "applied",
            OppStatus::Dismissed => "dismissed",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "interested" => OppStatus::Interested,
            "applied" => OppStatus::Applied,
            "dismissed" => OppStatus::Dismissed,
            _ => return None,
        })
    }
}

/// What is known about an opportunity. Empty text means unknown.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Opportunity {
    pub organizer: String,
    /// `YYYY-MM-DD` of the registration or submission deadline, when known.
    pub deadline: Option<String>,
    pub eligibility: String,
    /// Online, a place, or both.
    pub mode: String,
    pub cost: String,
    pub team: String,
    pub prize: String,
    /// True when deadline and eligibility were read on the opportunity's own page.
    pub checked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MailRef {
    pub account_id: String,
    pub thread_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: i64,
    pub source_id: i64,
    pub source_name: String,
    pub source_kind: SourceKind,
    pub url: Option<String>,
    /// The comment thread, when the story links elsewhere (Hacker News, Reddit).
    pub discussion: Option<String>,
    pub title: String,
    pub author: String,
    /// The start of the collected text.
    pub excerpt: String,
    pub published_ms: Option<i64>,
    pub found_ms: i64,
    /// Points and comments where the source has them, as text.
    pub signals: String,
    /// How many other sources carried the same story.
    pub coverage: u32,
    pub lane: Option<Lane>,
    pub score: Option<u32>,
    pub summary: String,
    pub why: String,
    pub tags: Vec<String>,
    pub opportunity: Option<Opportunity>,
    pub mark: Mark,
    pub opp_status: Option<OppStatus>,
    pub brief_id: Option<i64>,
    pub mail: Option<MailRef>,
    /// The WhatsApp chat this row stands for.
    pub chat: Option<String>,
    /// Whether this needs the owner: their own mark if they set one, else the verdict.
    pub important: bool,
    /// The owner's own mark, when they overruled the verdict.
    pub important_set: Option<bool>,
}

/// Which items a list shows. Everything set must match.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ItemFilter {
    pub lane: Option<Lane>,
    pub source_id: Option<i64>,
    pub mark: Option<Mark>,
    /// Words that must appear in the title, summary or text.
    pub query: Option<String>,
    /// Only stories judged worth attention (a lane other than none).
    pub relevant_only: bool,
    /// Only mail conversations and WhatsApp chats.
    pub private_only: bool,
    /// Only rows that count as important.
    pub important_only: bool,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

/// A view that can carry a saved filter.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ListName {
    Opportunities,
    Library,
    Inbox,
}

/// A saved filter of a view. Everything set must match. Which fields a view has:
/// all of them `source_id`, `query` and `condition`; the Library also `lane` and `saved_only`; the
/// Inbox `important_only`; Opportunities `deadline_within_days`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ViewFilter {
    pub source_id: Option<i64>,
    /// Words that must appear in the title, summary or text.
    pub query: Option<String>,
    pub lane: Option<Lane>,
    pub saved_only: bool,
    pub important_only: bool,
    /// A deadline from today to this many days ahead.
    pub deadline_within_days: Option<u32>,
    /// A condition in free words ("can enter alone"), answered by a model story by story.
    pub condition: Option<String>,
}

impl ViewFilter {
    pub fn is_empty(&self) -> bool {
        *self == ViewFilter::default()
    }
}

/// What a view shows under its saved filter.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ViewList {
    /// The saved filter that was applied; `None` when the view has none.
    pub filter: Option<ViewFilter>,
    pub items: Vec<Item>,
    /// Only the newest matching stories were looked at; there are older ones.
    pub limited: bool,
    /// Stories left out because the condition could not be answered for them.
    pub unchecked: u32,
    /// Why not, in words for the owner.
    pub problem: Option<String>,
}

/// How much of what a source brought was not worth showing, over the last four weeks. Only
/// sources with at least ten judged stories in that time have one.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SourceNoise {
    pub source_id: i64,
    pub judged: u32,
    pub not_worth: u32,
    /// `not_worth / judged`, from 0 to 1; noisy from `NOISY_SHARE`.
    pub share: f64,
}

/// What came after a time.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Arrived {
    pub since_ms: i64,
    /// Briefs written since, newest first.
    pub briefs: Vec<BriefRef>,
    /// Important messages that arrived since, from sources that are on.
    pub important: Vec<Item>,
    /// Stories of public sources found since, newest first, without those judged not worth
    /// showing or dismissed.
    pub stories: Vec<Item>,
    /// Opportunities, marked interested or found since, whose deadline is between the day of
    /// `since_ms` and seven days from today, soonest first.
    pub deadlines: Vec<Item>,
    /// Sources that are on and whose last read, since then, failed.
    pub failing: Vec<Source>,
}

/// When the owner last looked at Envoy.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Seen {
    pub last_seen_ms: i64,
    /// The time they had last looked before the latest absence of more than twelve hours.
    pub away_from_ms: Option<i64>,
}

/// One entry of a brief. The words are the model's; the link and source are the item's.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub item_id: i64,
    pub title: String,
    pub blurb: String,
    pub why: String,
    /// What the owner could do next, when there is something to do.
    #[serde(default)]
    pub action: String,
    pub url: Option<String>,
    pub source_name: String,
    /// The item as it is now; absent when it has since been removed.
    #[serde(default)]
    pub item: Option<Item>,
}

/// Tokens one model task used on one model.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct StepUsage {
    /// The task id, for example `envoy.judge`.
    pub task: String,
    /// `claude`, `openrouter` or `ollama`.
    pub provider: String,
    pub model: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
}

/// What a run or a brief used: tokens and what they ran on. No price is kept or estimated.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Usage {
    pub steps: Vec<StepUsage>,
    /// X posts read, which X charges for.
    pub x_posts: u32,
}

impl Usage {
    pub(crate) fn spend(&mut self, task: &str, on: &Resolved, used: ModelUsage) {
        let provider = serde_json::to_value(on.provider).ok().and_then(|v| v.as_str().map(str::to_string));
        self.step(StepUsage {
            task: task.into(),
            provider: provider.unwrap_or_default(),
            model: on.model.clone(),
            input_tokens: used.input_tokens,
            output_tokens: used.output_tokens,
        });
    }

    fn step(&mut self, more: StepUsage) {
        let same = |s: &&mut StepUsage| s.task == more.task && s.provider == more.provider && s.model == more.model;
        match self.steps.iter_mut().find(same) {
            Some(step) => {
                step.input_tokens += more.input_tokens;
                step.output_tokens += more.output_tokens;
            }
            None => self.steps.push(more),
        }
    }

    pub fn add(&mut self, other: &Usage) {
        other.steps.iter().cloned().for_each(|s| self.step(s));
        self.x_posts += other.x_posts;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Brief {
    pub id: i64,
    /// Local date, `YYYY-MM-DD`.
    pub day: String,
    pub created_ms: i64,
    pub headline: String,
    pub knowledge: Vec<Entry>,
    pub opportunities: Vec<Entry>,
    pub mail: Vec<Entry>,
    pub usage: Usage,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BriefRef {
    pub id: i64,
    pub day: String,
    pub headline: String,
    pub entries: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SourceError {
    pub source: String,
    pub message: String,
}

/// What a run did.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct RunReport {
    pub started_ms: i64,
    pub finished_ms: i64,
    pub sources_read: u32,
    pub new_items: u32,
    pub judged: u32,
    pub brief_made: bool,
    pub errors: Vec<SourceError>,
    /// Why something was skipped or failed as a whole, in words for the owner.
    pub note: Option<String>,
    pub usage: Usage,
    /// Messages found important for the first time in this run, for a notification.
    pub important: Vec<Notice>,
}

/// Who an important message is from. No message text.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Notice {
    pub item_id: i64,
    pub from: String,
    pub source_kind: String,
}

/// A message scored at least this much, in any lane but none, counts as important.
pub const IMPORTANT_SCORE: u32 = 7;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct RunStatus {
    pub running: bool,
    /// `collecting`, `judging`, `composing` or empty.
    pub step: String,
    pub detail: String,
    pub last: Option<RunReport>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RunWhat {
    /// Read only the WhatsApp chats that arrived, and judge what is new.
    Messages,
    /// Collect from sources that are due and judge what is new.
    Collect,
    /// Collect from every enabled source, judge, and write today's brief (replacing it if there is one).
    Brief,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// What the owner cares about, in their words.
    pub profile: String,
    /// Local time of day for the brief, `HH:MM`.
    pub brief_time: String,
    /// Minutes between collections.
    pub collect_every_min: u32,
    /// Most stories judged in one run.
    pub judge_limit: u32,
    /// Most X posts read in one day.
    pub x_daily_reads: u32,
    /// Keep running in the notification area when the window is closed.
    pub keep_in_tray: bool,
    /// Start with Windows.
    pub autostart: bool,
    /// Tell the owner when a new brief is ready.
    pub notify: bool,
    /// Days after which stories that were not kept are deleted.
    pub keep_days: u32,
    /// Read-only mode: Envoy changes nothing in Gmail and sends nothing to WhatsApp. On unless the
    /// owner turns it off.
    pub read_only: bool,
    /// Whether agents may connect. On unless the owner turns it off.
    #[serde(alias = "franziskaAccess")]
    pub agent_access: bool,
}

/// Settings fields to change, by their serialized names (`readOnly`); the rest stay as they are.
pub type SettingsPatch = serde_json::Map<String, serde_json::Value>;

impl Default for Settings {
    fn default() -> Self {
        Self {
            profile: String::new(),
            brief_time: "07:30".into(),
            collect_every_min: 180,
            judge_limit: 300,
            x_daily_reads: 100,
            keep_in_tray: true,
            autostart: false,
            notify: true,
            keep_days: 60,
            read_only: true,
            agent_access: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeyStatus {
    pub x: bool,
    pub reddit: bool,
}

/// The keys the owner can store. Each lives only in Windows Credential Manager.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum KeyName {
    X,
    Reddit,
}

impl KeyName {
    pub(crate) fn entry(self) -> &'static str {
        match self {
            KeyName::X => "x-bearer",
            KeyName::Reddit => "reddit-client",
        }
    }
}

/// Everything the first view needs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    /// Today's brief, or the latest earlier one.
    pub brief: Option<Brief>,
    pub is_today: bool,
    /// Opportunities marked interested whose deadline is within seven days.
    pub deadlines: Vec<Item>,
    pub status: RunStatus,
    pub keys: KeyStatus,
    /// Whether each task a brief needs has a model chosen.
    pub model_ready: bool,
    /// Why not, naming the first task without one.
    pub model_problem: Option<String>,
    pub profile_set: bool,
    pub sources_enabled: u32,
    pub last_collect_ms: Option<i64>,
    /// Stories collected and waiting to be judged.
    pub waiting: u32,
}

/// What collecting from a source once would bring, without storing anything.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Trial {
    pub count: u32,
    pub titles: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::Settings;

    /// AC28: read-only mode is on for a new install and for settings saved before it existed.
    #[test]
    fn read_only_mode_is_on_unless_the_owner_turned_it_off() {
        assert!(Settings::default().read_only);
        let older: Settings = serde_json::from_str(r#"{"profile":"x","keepInTray":true}"#).unwrap();
        assert!(older.read_only);
        let off: Settings = serde_json::from_str(r#"{"readOnly":false}"#).unwrap();
        assert!(!off.read_only);
    }
}
