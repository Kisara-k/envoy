// Mirrors crates/digest/src/model.rs by hand; change both together.
import type { Call } from "../agent-kit/models";

export type SourceKind = "feed" | "hacker_news" | "reddit" | "x" | "devpost" | "page" | "mail" | "whatsapp";
export type Lane = "knowledge" | "opportunity" | "mail" | "none";
export type Mark = "none" | "saved" | "dismissed" | "more" | "less";
export type OppStatus = "interested" | "applied" | "dismissed";
export type RunWhat = "messages" | "collect" | "brief";
export type KeyName = "x" | "reddit";

export interface SourceConfig {
  target: string;
  minPoints?: number | null;
  limit?: number | null;
  query?: string | null;
  /** WhatsApp: also read group chats. */
  groups?: boolean;
}

export interface Source {
  /** 0 for a source that is not stored yet. */
  id: number;
  kind: SourceKind;
  name: string;
  config: SourceConfig;
  laneHint: Lane | null;
  enabled: boolean;
  everyMin: number;
  lastRunMs: number | null;
  lastOkMs: number | null;
  lastError: string | null;
  itemCount: number;
}

export interface Opportunity {
  organizer: string;
  /** YYYY-MM-DD */
  deadline: string | null;
  eligibility: string;
  mode: string;
  cost: string;
  team: string;
  prize: string;
  /** True when the deadline was found on the opportunity's own page. */
  checked: boolean;
}

export interface Item {
  id: number;
  sourceId: number;
  sourceName: string;
  sourceKind: SourceKind;
  url: string | null;
  discussion: string | null;
  title: string;
  author: string;
  excerpt: string;
  publishedMs: number | null;
  foundMs: number;
  signals: string;
  coverage: number;
  lane: Lane | null;
  score: number | null;
  summary: string;
  why: string;
  tags: string[];
  opportunity: Opportunity | null;
  mark: Mark;
  oppStatus: OppStatus | null;
  briefId: number | null;
  mail: { accountId: string; threadId: string } | null;
  /** The WhatsApp chat this row stands for. */
  chat: string | null;
  /** Whether this needs the owner: their own mark if they set one, else the verdict. */
  important: boolean;
  importantSet: boolean | null;
}

export interface ItemFilter {
  lane?: Lane | null;
  sourceId?: number | null;
  mark?: Mark | null;
  query?: string | null;
  relevantOnly?: boolean;
  /** Only mail conversations and WhatsApp chats. */
  privateOnly?: boolean;
  importantOnly?: boolean;
  limit?: number | null;
  offset?: number | null;
}

/** A view that can carry a saved filter. */
export type ListName = "opportunities" | "library" | "inbox";

/** A saved filter of a view; everything set must match. All views have sourceId, query and condition. */
export interface ViewFilter {
  sourceId: number | null;
  query: string | null;
  /** Library only. */
  lane: Lane | null;
  /** Library only. */
  savedOnly: boolean;
  /** Inbox only. */
  importantOnly: boolean;
  /** Opportunities only. */
  deadlineWithinDays: number | null;
  /** A condition in free words, answered by a model story by story. */
  condition: string | null;
}

export interface ViewList {
  filter: ViewFilter | null;
  items: Item[];
  /** Only the newest matching stories were looked at. */
  limited: boolean;
  /** Stories left out because the condition could not be answered for them. */
  unchecked: number;
  problem: string | null;
}

/** How much of a source's last four weeks was not worth showing (from ten judged stories on). */
export interface SourceNoise {
  sourceId: number;
  judged: number;
  notWorth: number;
  share: number;
}

/** From this share on a source counts as noisy (crates/digest/src/views.rs). */
export const NOISY_SHARE = 0.8;

export interface Entry {
  itemId: number;
  title: string;
  blurb: string;
  why: string;
  action: string;
  url: string | null;
  sourceName: string;
  item: Item | null;
}

/** Tokens one model task used on one model. */
export interface StepUsage {
  /** The task id, for example "envoy.judge". */
  task: string;
  provider: string;
  model: string;
  inputTokens: number;
  outputTokens: number;
}

/** What a run or a brief used. No price is kept or estimated. */
export interface Usage {
  steps: StepUsage[];
  xPosts: number;
}

export interface Brief {
  id: number;
  day: string;
  createdMs: number;
  headline: string;
  knowledge: Entry[];
  opportunities: Entry[];
  mail: Entry[];
  usage: Usage;
}

export interface BriefRef {
  id: number;
  day: string;
  headline: string;
  entries: number;
}

export interface RunReport {
  startedMs: number;
  finishedMs: number;
  sourcesRead: number;
  newItems: number;
  judged: number;
  briefMade: boolean;
  errors: { source: string; message: string }[];
  note: string | null;
  usage: Usage;
  important: { itemId: number; from: string; sourceKind: string }[];
}

// Mirrors crates/whatsapp/src/model.rs.
export type LinkState = "off" | "starting" | "pairing" | "connected" | "unavailable";

export interface LinkStatus {
  state: LinkState;
  /** A session exists (it may be reconnecting). */
  linked: boolean;
  /** The code to scan, as rows of 1 (dark) and 0, while pairing. */
  code: string[] | null;
  message: string | null;
  chats: number;
  messages: number;
}

export interface ChatMessage {
  id: string;
  senderName: string;
  tsMs: number;
  text: string;
  fromMe: boolean;
}

export interface RunStatus {
  running: boolean;
  step: string;
  detail: string;
  last: RunReport | null;
}

export interface Settings {
  profile: string;
  briefTime: string;
  collectEveryMin: number;
  judgeLimit: number;
  xDailyReads: number;
  keepInTray: boolean;
  autostart: boolean;
  notify: boolean;
  keepDays: number;
  /** Read-only mode: nothing changed in Gmail, nothing sent to WhatsApp. */
  readOnly: boolean;
  /** Whether Franziska may connect. Nothing serves her yet. */
  franziskaAccess: boolean;
}

/** Something that is no longer as it was (crates/digest/src/host.rs). "everything": another program wrote. */
export type Changed =
  | { kind: "source" | "item"; id: number }
  | { kind: "view"; id: string }
  | { kind: "settings" | "profile" | "keys" | "everything" };

export interface KeyStatus {
  x: boolean;
  reddit: boolean;
}

export interface Overview {
  brief: Brief | null;
  isToday: boolean;
  deadlines: Item[];
  status: RunStatus;
  keys: KeyStatus;
  /** Whether each task a brief needs has a model chosen. */
  modelReady: boolean;
  /** Why not, naming the first task without one. */
  modelProblem: string | null;
  profileSet: boolean;
  sourcesEnabled: number;
  lastCollectMs: number | null;
  waiting: number;
}

/** What came after a time. No command: the window does not list it yet. */
export interface Arrived {
  sinceMs: number;
  briefs: BriefRef[];
  important: Item[];
  stories: Item[];
  deadlines: Item[];
  failing: Source[];
}

/** When the owner last looked at Envoy; the shell keeps it. */
export interface Seen {
  lastSeenMs: number;
  awayFromMs: number | null;
}

export interface Trial {
  count: number;
  titles: string[];
}

/** Mirrors src-tauri/src/digest_commands.rs. */
export interface DigestApi {
  overview(): Promise<Overview>;
  listBriefs(): Promise<BriefRef[]>;
  getBrief(id: number): Promise<Brief>;
  briefMarkdown(id: number): Promise<string>;
  runNow(what: RunWhat): Promise<RunReport>;
  runStatus(): Promise<RunStatus>;
  listItems(filter: ItemFilter): Promise<Item[]>;
  viewFilter(name: ListName): Promise<ViewFilter | null>;
  /** Saves a view's filter; null clears it. */
  setView(name: ListName, filter: ViewFilter | null): Promise<ViewFilter | null>;
  /** A view's list under its saved filter; a condition in free words can take a while. */
  view(name: ListName, list: ItemFilter): Promise<ViewList>;
  sourceNoise(): Promise<SourceNoise[]>;
  markItem(id: number, mark: Mark): Promise<void>;
  setOpportunityStatus(id: number, status: OppStatus | null): Promise<void>;
  /** The owner's own word on a message; null goes back to Envoy's verdict. */
  setImportant(id: number, important: boolean | null): Promise<void>;
  listSources(): Promise<Source[]>;
  starterSources(): Promise<Source[]>;
  saveSource(source: Source): Promise<Source>;
  deleteSource(id: number): Promise<void>;
  trySource(source: Source): Promise<Trial>;
  getSettings(): Promise<Settings>;
  /** Saves only the fields given; the others stay as they are stored. */
  saveSettings(patch: Partial<Settings>): Promise<Settings>;
  keyStatus(): Promise<KeyStatus>;
  setKey(name: KeyName, value: string): Promise<void>;
  /** The Models page's commands: providers, presets and the preset of each task. */
  modelsUi: Call;
  /** Calls back with the progress of runs, whoever started them. Returns how to stop listening. */
  onRun(listener: (status: RunStatus) => void): Promise<() => void>;
  /** Calls back after any change, whoever made it. Returns how to stop listening. */
  onDataChanged(listener: (changed: Changed[]) => void): Promise<() => void>;

  whatsappStatus(): Promise<LinkStatus>;
  whatsappLink(): Promise<LinkStatus>;
  whatsappUnlink(): Promise<LinkStatus>;
  whatsappMessages(chat: string): Promise<ChatMessage[]>;
  whatsappSend(chat: string, text: string): Promise<void>;
  /** Calls back when the link's state changed or a message was stored. */
  onWhatsApp(listener: () => void): Promise<() => void>;
}
