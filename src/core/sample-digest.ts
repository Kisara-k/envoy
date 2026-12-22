// Sample briefs, stories and sources for working on the interface in a browser. Loaded only by
// the dev server (see api.ts). `?empty` gives the first-run state; `?trouble` a failing run and a
// condition no model answers; `?filter` starts with a filter on each view; `?broken` lists that fail.
import { makeFakeCall, sampleData } from "../agent-kit/models/demo";
import type { ModelsData } from "../agent-kit/models/types";
import type {
  Brief,
  Changed,
  ChatMessage,
  DigestApi,
  Entry,
  Item,
  ItemFilter,
  Lane,
  LinkStatus,
  ListName,
  Opportunity,
  RunStatus,
  Settings,
  Source,
  SourceKind,
  ViewFilter,
} from "./digest-types";

const HOUR = 3_600_000;
const wait = (ms = 160) => new Promise((r) => setTimeout(r, ms));
const step = (task: string, model: string, inputTokens: number, outputTokens: number) => ({
  task,
  provider: "claude",
  model,
  inputTokens,
  outputTokens,
});
const day = (offset: number) => {
  const d = new Date(Date.now() + offset * 24 * HOUR);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/** Envoy's tasks and the three presets, chosen unless this is the first run. */
function sampleModels(chosen: boolean): ModelsData {
  const data = sampleData();
  const task = (name: string, description: string, starts_at: string) => ({
    app: "envoy",
    name,
    description,
    starts_at,
    needs: [],
    preset: starts_at,
  });
  data.tasks = {
    "envoy.judge": task("Judge items", "Decides which new stories are worth your attention", "quick"),
    "envoy.judge_mail": task(
      "Judge mail and messages",
      "Decides which messages need you, for the accounts you switched on",
      "quick",
    ),
    "envoy.brief": task("Write the brief", "Chooses and words the daily brief", "deep"),
    "envoy.assistant": task("Assistant", "Carries out what you ask", "standard"),
  };
  if (chosen)
    data.presets = data.presets.map((p) => ({
      ...p,
      provider: "claude",
      model: p.id === "deep" ? "sample-large" : "sample-small",
    }));
  return data;
}

export function sampleDigest(): DigestApi {
  const params = new URLSearchParams(location.search);
  const empty = params.has("empty");
  const trouble = params.has("trouble");
  const now = Date.now();

  let nextId = 1;
  const source = (kind: SourceKind, name: string, target: string, more: Partial<Source> = {}): Source => ({
    id: nextId++,
    kind,
    name,
    config: { target },
    laneHint: null,
    enabled: true,
    everyMin: 180,
    lastRunMs: now - HOUR,
    lastOkMs: now - HOUR,
    lastError: null,
    itemCount: 12,
    ...more,
  });
  const sources: Source[] = empty
    ? []
    : [
        source("hacker_news", "Hacker News front page", "", {
          itemCount: 48,
          config: { target: "", minPoints: 150 },
        }),
        source("feed", "Meridian Labs research blog", "https://meridian.example/feed.xml", { itemCount: 9 }),
        source(
          "feed",
          "The Local Inference Letter, weekly edition for people running models at home",
          "https://letter.example/rss",
          { everyMin: 1440 },
        ),
        source("reddit", "r/LocalLLaMA", "LocalLLaMA", {
          lastOkMs: null,
          lastError: "Reddit needs an API client. Add its id and secret in Settings",
          itemCount: 0,
        }),
        source("x", "Research accounts list", "list:184467", { itemCount: 21, everyMin: 360 }),
        source("devpost", "Devpost hackathons", "", { laneHint: "opportunity", everyMin: 720, itemCount: 9 }),
        source("page", "University IEEE branch events", "https://ieee.uni.example/events", {
          laneHint: "opportunity",
          everyMin: 720,
          itemCount: 2,
        }),
        source("mail", "ada@example.com", "acc-1", { everyMin: 60, itemCount: 14 }),
        source("mail", "ada.work@example.com", "acc-2", {
          enabled: false,
          lastRunMs: null,
          lastOkMs: null,
          itemCount: 0,
        }),
        source("whatsapp", "WhatsApp", "", { everyMin: 15, itemCount: 4, lastOkMs: now - 4 * 60_000 }),
      ];

  const item = (
    sourceIndex: number,
    lane: Lane,
    score: number,
    title: string,
    summary: string,
    why: string,
    more: Partial<Item> = {},
  ): Item => {
    const from = sources[sourceIndex];
    const id = nextId++;
    const made: Item = {
      id,
      sourceId: from.id,
      sourceName: from.name,
      sourceKind: from.kind,
      url:
        from.kind === "mail" ? `https://mail.google.com/mail/#all/t${id}` : `https://stories.example/${id}`,
      discussion: from.kind === "hacker_news" ? `https://news.ycombinator.com/item?id=${id}` : null,
      title,
      author: "",
      excerpt: summary,
      publishedMs: now - (id % 30) * HOUR,
      foundMs: now - (id % 20) * HOUR,
      signals: from.kind === "hacker_news" ? `${200 + id * 7} points, ${40 + id} comments` : "",
      coverage: 0,
      lane,
      score,
      summary,
      why,
      tags: [],
      opportunity: null,
      mark: "none",
      oppStatus: null,
      briefId: null,
      mail: from.kind === "mail" ? { accountId: from.config.target, threadId: `t${id}` } : null,
      chat: null,
      important: false,
      importantSet: null,
      ...more,
    };
    if (from.kind === "whatsapp") made.url = null;
    made.important = made.importantSet ?? (lane !== "none" && score >= 7);
    return made;
  };
  const opp = (more: Partial<Opportunity>): Opportunity => ({
    organizer: "",
    deadline: null,
    eligibility: "",
    mode: "",
    cost: "",
    team: "",
    prize: "",
    checked: false,
    ...more,
  });

  const items: Item[] = empty
    ? []
    : [
        item(
          1,
          "knowledge",
          9,
          "Meridian releases a 4-bit quantisation method that keeps tool-calling accuracy",
          "A new quantisation scheme is reported to hold function-calling accuracy within one point of full precision on three open models, with code and weights published.",
          "You run agents on local models, and tool calling is where small quantised models usually fail.",
          { coverage: 2, tags: ["local AI", "quantisation"] },
        ),
        item(
          0,
          "knowledge",
          8,
          "A terminal agent harness in 900 lines, with a write-up of what was left out",
          "The author rebuilt a coding agent loop from scratch and documents which features of larger harnesses turned out not to matter in their tests.",
          "A compact reference for the agent tooling you are building.",
          { tags: ["agents", "dev tools"] },
        ),
        item(
          4,
          "knowledge",
          8,
          "Desktop automation benchmark adds Windows tasks; best model completes 61%",
          "The benchmark's maintainers added 120 Windows tasks. The strongest published agent completes 61% of them, against 74% on the earlier Linux set.",
          "Windows desktop automation is one of your stated interests and has had little public measurement.",
          { tags: ["desktop automation"] },
        ),
        item(
          2,
          "knowledge",
          7,
          "Notes on running a 30B model on a single 16 GB card",
          "A practical write-up covering offloading, context length and measured tokens per second for several configurations.",
          "Matches the hardware class you work on.",
          { tags: ["local AI"] },
        ),
        item(
          0,
          "knowledge",
          6,
          "Show HN: a tiny library for streaming JSON from language models",
          "A small parser that yields partial objects while the model is still writing.",
          "Useful for tools that show progress, though not new in approach.",
          { tags: ["dev tools"] },
        ),
        item(
          5,
          "opportunity",
          9,
          "Open Agents Challenge",
          "An online hackathon for agent tooling with a student track. Teams of up to four build an open-source agent or agent tool in two weeks.",
          "A student track, a field you work in, and a deadline you can still make.",
          {
            opportunity: opp({
              organizer: "Agents Collective",
              deadline: day(5),
              eligibility: "Students and recent graduates worldwide",
              mode: "Online",
              cost: "Free",
              team: "1 to 4",
              prize: "$50,000 in prizes",
              checked: true,
            }),
            oppStatus: "interested",
          },
        ),
        item(
          6,
          "opportunity",
          8,
          "IEEE student branch: call for project showcase submissions",
          "The branch is collecting final-year projects for its annual showcase, with a short written abstract required.",
          "Your final-year project would fit, and it is local.",
          {
            opportunity: opp({
              organizer: "IEEE Student Branch",
              deadline: day(12),
              eligibility: "Undergraduates of the university",
              mode: "On campus",
              checked: false,
            }),
          },
        ),
        item(
          5,
          "opportunity",
          7,
          "Tiny Models Cup",
          "A contest to build the most capable assistant under a 2 GB memory limit.",
          "Close to your local AI work, but the rules are still thin.",
          {
            opportunity: opp({
              organizer: "Edge ML Forum",
              mode: "Online",
              prize: "Hardware for the top three",
            }),
          },
        ),
        item(
          5,
          "opportunity",
          6,
          "Graphics Jam: real-time avatars",
          "A weekend jam on real-time avatar rendering.",
          "Related to your avatar interest; the deadline has passed.",
          { opportunity: opp({ deadline: day(-2), mode: "Online", checked: true }), oppStatus: "applied" },
        ),
        item(
          7,
          "mail",
          9,
          "Can you confirm Thursday's review slot?",
          "Your supervisor asks you to confirm a 30 minute project review on Thursday and to send the draft report the day before.",
          "A person is waiting for a reply, and there is a date attached.",
          { author: "Dr. Perera <perera@uni.example>" },
        ),
        item(
          7,
          "mail",
          7,
          "Scholarship office: bank details form due Friday",
          "The scholarship office needs the signed bank details form by Friday to pay the next instalment.",
          "A payment depends on a form with a deadline.",
          { author: "Scholarship Office <grants@uni.example>" },
        ),
        item(
          0,
          "none",
          2,
          "A startup raised a large round for an AI sales assistant",
          "Funding news without technical content.",
          "Not in your fields.",
        ),
        item(
          1,
          "none",
          3,
          "Meridian is hiring a head of partnerships",
          "A job posting for a non-technical role.",
          "Not relevant to you.",
        ),
        item(
          2,
          "knowledge",
          5,
          "Ten prompts that will change how you work",
          "A list of general prompting tips.",
          "Generic, and nothing you do not already know.",
        ),
        item(
          9,
          "mail",
          9,
          "Priya Raman",
          "Priya asks whether you can take over tomorrow's 9:00 demo slot, and needs an answer tonight so she can tell the organisers.",
          "A direct question with a deadline tonight.",
          {
            author: "Priya Raman",
            chat: "15550001@s.whatsapp.net",
            foundMs: now - 6 * 60_000,
            publishedMs: now - 7 * 60_000,
          },
        ),
        item(
          9,
          "mail",
          8,
          "Amma",
          "Your mother says the courier needs someone at home between 2 and 4 on Saturday and asks if you will be there.",
          "Family asking you to confirm a time.",
          {
            author: "Amma",
            chat: "15550002@s.whatsapp.net",
            foundMs: now - 50 * 60_000,
            publishedMs: now - 52 * 60_000,
          },
        ),
        item(
          9,
          "none",
          2,
          "Kavin",
          "Kavin sent a meme and a laughing reply to yesterday's joke.",
          "Small talk, nothing to answer.",
          {
            author: "Kavin",
            chat: "15550003@s.whatsapp.net",
            foundMs: now - 2 * HOUR,
            publishedMs: now - 2 * HOUR,
          },
        ),
        item(
          9,
          "none",
          3,
          "Batch of 2024, the group with the very long name that nobody ever shortened",
          "Several people are discussing where to have dinner on Friday; nobody has asked you anything.",
          "Group chatter that does not need you.",
          { author: "Nila", chat: "1203630@g.us", foundMs: now - 3 * HOUR, publishedMs: now - 3 * HOUR },
        ),
        item(
          7,
          "none",
          1,
          "Your statement for November is ready",
          "A monthly notice that a statement can be downloaded.",
          "A routine notification.",
          { author: "Northfield Bank <no-reply@northfield.example>", foundMs: now - 5 * HOUR },
        ),
        item(
          7,
          "none",
          2,
          "Last chance: 40% off annual plans",
          "A promotion for a subscription you do not use.",
          "Promotion.",
          { author: "Notely <offers@notely.example>", foundMs: now - 9 * HOUR, importantSet: null },
        ),
      ];

  const entry = (index: number, title: string, blurb: string, action = ""): Entry => {
    const it = items[index];
    return {
      itemId: it.id,
      title,
      blurb,
      why: it.why,
      action,
      url: it.url,
      sourceName: it.sourceName,
      item: it,
    };
  };
  let brief: Brief | null = empty
    ? null
    : {
        id: 1,
        day: day(0),
        createdMs: now - 2 * HOUR,
        headline:
          "A quantisation result worth testing on your own agents, one hackathon closing in five days, and two messages waiting on you.",
        knowledge: [
          entry(
            0,
            "4-bit quantisation that keeps tool calling intact",
            "Meridian reports a quantisation method that stays within one point of full-precision function-calling accuracy on three open models. Code and weights are public.",
          ),
          entry(
            1,
            "A 900-line agent harness and what it leaves out",
            "A from-scratch coding agent loop with notes on which features of larger harnesses made no measurable difference.",
          ),
          entry(
            2,
            "First public numbers for agents on Windows desktops",
            "A desktop automation benchmark added 120 Windows tasks; the best published agent finishes 61% of them.",
          ),
          entry(
            3,
            "A 30B model on one 16 GB card, measured",
            "Configurations, context lengths and tokens per second for running a 30B model on a single mid-range GPU.",
          ),
        ],
        opportunities: [
          entry(
            5,
            "Open Agents Challenge (student track)",
            "A two-week online hackathon for open-source agents and agent tools, for teams of up to four.",
            "Register your team",
          ),
          entry(
            6,
            "IEEE branch project showcase",
            "The student branch is collecting final-year projects for its annual showcase; an abstract is required.",
            "Check the deadline on the page",
          ),
        ],
        mail: [
          entry(
            9,
            "Confirm Thursday's review slot",
            "Your supervisor wants a confirmation for a 30 minute review on Thursday, and the draft report a day earlier.",
            "Reply to confirm",
          ),
          entry(
            10,
            "Bank details form due Friday",
            "The scholarship office needs the signed form by Friday to pay the next instalment.",
            "Send the signed form",
          ),
        ],
        usage: {
          steps: [
            step("envoy.judge", "sample-small", 52_300, 8_400),
            step("envoy.judge_mail", "sample-small", 8_700, 1_400),
            step("envoy.brief", "sample-large", 14_200, 1_900),
          ],
          xPosts: 21,
        },
      };
  if (brief) for (const e of [...brief.knowledge, ...brief.opportunities, ...brief.mail]) e.item!.briefId = 1;

  let settings: Settings = {
    profile: empty
      ? ""
      : "Final-year computer science student. I build AI agents and tools that run on my own machine.\nI care about: local models, agent tooling, desktop automation, developer tools, real-time graphics.\nI do not care about: funding news, crypto, generic productivity tips.",
    briefTime: "07:30",
    collectEveryMin: 180,
    judgeLimit: 300,
    xDailyReads: 100,
    keepInTray: true,
    autostart: false,
    notify: true,
    keepDays: 60,
    readOnly: true,
    franziskaAccess: true,
  };
  const keys = { x: !empty, reddit: false };
  const models = makeFakeCall(sampleModels(!empty)).call;
  const status: RunStatus = {
    running: false,
    step: "",
    detail: "",
    last: empty
      ? null
      : {
          startedMs: now - HOUR,
          finishedMs: now - HOUR + 41_000,
          sourcesRead: 8,
          newItems: 37,
          judged: 37,
          briefMade: false,
          errors: [
            {
              source: "r/LocalLLaMA",
              message: "Reddit needs an API client. Add its id and secret in Settings",
            },
          ],
          note: null,
          important: [],
          usage: { steps: [step("envoy.judge", "sample-small", 21_000, 3_400)], xPosts: 6 },
        },
  };
  // WhatsApp: linked in the sample, not linked on the empty one; "?pairing" keeps the code up.
  const link: LinkStatus = {
    state: empty ? "off" : "connected",
    linked: !empty,
    code: null,
    message: null,
    chats: empty ? 0 : 4,
    messages: empty ? 0 : 31,
  };
  const chatListeners = new Set<() => void>();
  const chatChanged = () => chatListeners.forEach((l) => l());
  // Not a real code: the three corner marks and noise, enough to check the layout.
  const sampleCode = (): string[] => {
    const n = 33;
    const corner = (r: number, c: number) => {
      for (const [r0, c0] of [
        [0, 0],
        [0, n - 7],
        [n - 7, 0],
      ]) {
        const y = r - r0;
        const x = c - c0;
        if (y >= 0 && y < 7 && x >= 0 && x < 7)
          return y === 0 || y === 6 || x === 0 || x === 6 || (y >= 2 && y <= 4 && x >= 2 && x <= 4)
            ? "1"
            : "0";
      }
      return null;
    };
    return Array.from({ length: n }, (_, r) =>
      Array.from(
        { length: n },
        (_, c) => corner(r, c) ?? ((r * 7 + c * 13 + r * c) % 5 < 2 ? "1" : "0"),
      ).join(""),
    );
  };
  const m = (id: string, senderName: string, minutesAgo: number, text: string): ChatMessage => ({
    id,
    senderName,
    tsMs: now - minutesAgo * 60_000,
    text,
    fromMe: senderName === "",
  });
  const chats: Record<string, ChatMessage[]> = {
    "15550001@s.whatsapp.net": [
      m("p1", "Priya Raman", 190, "Rehearsal went fine, slides are in the shared folder"),
      m("p2", "", 185, "Great, I will look tonight"),
      m("p3", "Priya Raman", 9, "Small problem: I have a clash tomorrow morning."),
      m(
        "p4",
        "Priya Raman",
        7,
        "Could you take the 9:00 demo slot instead of me? I need to tell the organisers tonight, so please let me know either way.",
      ),
    ],
    "15550002@s.whatsapp.net": [
      m("a1", "Amma", 55, "The courier called. They come Saturday between 2 and 4."),
      m("a2", "Amma", 52, "Will you be home then? Someone has to sign."),
    ],
    "15550003@s.whatsapp.net": [m("k1", "Kavin", 121, "[image]"), m("k2", "Kavin", 120, "hahaha I cannot")],
    "1203630@g.us": [
      m("g1", "Nila", 200, "Friday dinner, where?"),
      m("g2", "Arun", 195, "The usual place?"),
      m("g3", "Nila", 180, "Fine by me"),
    ],
  };

  const none: ViewFilter = {
    sourceId: null,
    query: null,
    lane: null,
    savedOnly: false,
    importantOnly: false,
    deadlineWithinDays: null,
    condition: null,
  };
  const filters: Partial<Record<ListName, ViewFilter>> = params.has("filter")
    ? {
        opportunities: { ...none, deadlineWithinDays: 14, condition: "I can enter alone" },
        library: { ...none, condition: "about running models on my own computer" },
        inbox: { ...none, condition: "asks me to answer" },
      }
    : {};
  // Stands in for the model's yes or no on a condition.
  const fits = (i: Item) =>
    /alone|quantis|single|30B|terminal|confirm|take over|be there/i.test(
      `${i.title} ${i.summary} ${i.opportunity?.team === "1 to 4" ? "alone" : ""}`,
    );
  const list = (filter: ItemFilter): Item[] => {
    const words = (filter.query ?? "").toLowerCase().split(/\s+/).filter(Boolean);
    const found = items
      .filter((i) => !filter.lane || i.lane === filter.lane)
      .filter((i) => !filter.sourceId || i.sourceId === filter.sourceId)
      .filter((i) => (filter.mark ? i.mark === filter.mark : i.mark !== "dismissed"))
      .filter((i) => !filter.relevantOnly || (i.lane !== null && i.lane !== "none"))
      .filter((i) => !filter.privateOnly || i.sourceKind === "mail" || i.sourceKind === "whatsapp")
      .filter((i) => !filter.privateOnly || sources.some((src) => src.id === i.sourceId && src.enabled))
      .filter((i) => !filter.importantOnly || i.important)
      .filter((i) => words.every((w) => `${i.title} ${i.summary}`.toLowerCase().includes(w)))
      .sort((a, b) =>
        filter.privateOnly
          ? (b.publishedMs ?? b.foundMs) - (a.publishedMs ?? a.foundMs)
          : b.foundMs - a.foundMs,
      );
    const from = filter.offset ?? 0;
    return found.slice(from, from + (filter.limit ?? 50)).map((i) => ({ ...i }));
  };

  const dataListeners = new Set<(changed: Changed[]) => void>();
  const changed = (...what: Changed[]) => dataListeners.forEach((l) => l(what));
  const listeners = new Set<(s: RunStatus) => void>();
  const tell = (step: string, detail: string) => {
    Object.assign(status, { running: step !== "", step, detail });
    listeners.forEach((l) => l({ ...status }));
  };
  const starters = (): Source[] =>
    [
      source("hacker_news", "Hacker News front page", ""),
      source("feed", "OpenAI news", "https://openai.com/news/rss.xml"),
      source("feed", "Hugging Face blog", "https://huggingface.co/blog/feed.xml"),
      source("devpost", "Devpost hackathons", "", { laneHint: "opportunity" }),
    ]
      .map((s) => ({ ...s, id: 0, lastRunMs: null, lastOkMs: null, itemCount: 0 }))
      .filter((s) => !sources.some((h) => h.name === s.name));

  return {
    async overview() {
      await wait();
      const soon = day(7);
      const { tasks } = (await models("get", {})) as ModelsData;
      const modelProblem =
        ["envoy.judge", "envoy.judge_mail", "envoy.brief"]
          .map((id) => tasks[id]?.resolved?.problem?.message)
          .find(Boolean) ?? null;
      return {
        brief,
        isToday: brief?.day === day(0),
        deadlines: items.filter((i) => {
          const d = i.opportunity?.deadline;
          return i.oppStatus === "interested" && d && d >= day(0) && d <= soon;
        }),
        status: { ...status },
        keys: { ...keys },
        modelReady: !modelProblem,
        modelProblem,
        profileSet: settings.profile.trim() !== "",
        sourcesEnabled: sources.filter((s) => s.enabled).length,
        lastCollectMs: empty ? null : now - HOUR,
        waiting: empty ? items.length : 0,
      };
    },
    async listBriefs() {
      await wait();
      if (!brief) return [];
      return [
        { id: 1, day: brief.day, headline: brief.headline, entries: 8 },
        { id: 1, day: day(-1), headline: "A quiet day: one release note worth reading.", entries: 1 },
        {
          id: 1,
          day: day(-2),
          headline: "Two papers on agent memory and a grant call for student research.",
          entries: 5,
        },
      ];
    },
    async getBrief() {
      await wait();
      if (!brief) throw { kind: "not_found", message: "That brief no longer exists" };
      return brief;
    },
    async briefMarkdown() {
      return `# Envoy brief, ${brief?.day}\n\n${brief?.headline}\n`;
    },
    async runNow(what) {
      tell("collecting", `Reading ${sources.filter((s) => s.enabled).length} sources`);
      await wait(900);
      if (trouble) {
        tell("", "");
        throw { kind: "offline", message: "Could not reach any source, so no brief was written" };
      }
      tell("judging", "Judged 20 of 37 stories");
      await wait(900);
      if (what === "brief") {
        tell("composing", "Writing the brief");
        await wait(1100);
        if (brief) brief = { ...brief, day: day(0), createdMs: Date.now() };
      }
      const report = {
        ...status.last!,
        startedMs: Date.now() - 3000,
        finishedMs: Date.now(),
        briefMade: what === "brief",
      };
      status.last = report;
      tell("", "");
      return report;
    },
    async runStatus() {
      return { ...status };
    },
    async listItems(filter) {
      await wait();
      return list(filter);
    },
    async viewFilter(name) {
      return filters[name] ?? null;
    },
    async setView(name, filter) {
      if (filter) filters[name] = filter;
      else delete filters[name];
      changed({ kind: "view", id: name });
      return filter;
    },
    async view(name, choice) {
      const filter = filters[name] ?? null;
      await wait(filter?.condition ? 700 : 160);
      if (params.has("broken")) throw { kind: "other", message: "Local store error: the database is busy" };
      const base: ItemFilter = {
        ...choice,
        ...(name === "opportunities" ? { lane: "opportunity" as const } : {}),
        ...(name === "inbox" ? { privateOnly: true } : {}),
      };
      const result = {
        filter,
        items: [] as Item[],
        limited: false,
        unchecked: 0,
        problem: null as string | null,
      };
      if (!filter) return { ...result, items: list(base) };
      const until = day(filter.deadlineWithinDays ?? 0);
      const passing = list({ ...base, offset: 0, limit: 200 }).filter((i) => {
        const d = i.opportunity?.deadline;
        return (
          (!filter.sourceId || i.sourceId === filter.sourceId) &&
          (!filter.lane || i.lane === filter.lane) &&
          (!filter.savedOnly || i.mark === "saved") &&
          (!filter.importantOnly || i.important) &&
          (filter.deadlineWithinDays === null || (!!d && d >= day(0) && d <= until))
        );
      });
      if (filter.condition && trouble)
        return { ...result, unchecked: passing.length, problem: "Could not reach Claude. Try again later" };
      const from = choice.offset ?? 0;
      const shown = filter.condition ? passing.filter(fits) : passing;
      return { ...result, items: shown.slice(from, from + (choice.limit ?? 60)) };
    },
    async sourceNoise() {
      await wait();
      const share = (index: number, judged: number, notWorth: number) => ({
        sourceId: sources[index].id,
        judged,
        notWorth,
        share: notWorth / judged,
      });
      return empty ? [] : [share(0, 48, 21), share(2, 24, 21), share(7, 14, 9)].filter((n) => n.sourceId);
    },
    async markItem(id, mark) {
      const found = items.find((i) => i.id === id);
      if (found) found.mark = mark;
      changed({ kind: "item", id });
    },
    async setImportant(id, important) {
      const found = items.find((i) => i.id === id);
      if (!found) return;
      found.importantSet = important;
      found.important =
        important ?? (found.lane !== null && found.lane !== "none" && (found.score ?? 0) >= 7);
      changed({ kind: "item", id });
    },
    async setOpportunityStatus(id, value) {
      const found = items.find((i) => i.id === id);
      if (found) found.oppStatus = value;
      changed({ kind: "item", id });
    },
    async listSources() {
      await wait();
      return sources.map((s) => ({ ...s }));
    },
    async starterSources() {
      return starters();
    },
    async saveSource(given) {
      await wait();
      if ((given.kind === "feed" || given.kind === "page") && !/^https?:\/\//.test(given.config.target))
        throw { kind: "other", message: "Give the full web address, starting with https://" };
      const at = sources.findIndex((s) => s.id === given.id && given.id !== 0);
      const saved = { ...given, id: given.id || nextId++, name: given.name || given.config.target };
      if (at >= 0) sources[at] = saved;
      else sources.push(saved);
      changed({ kind: "source", id: saved.id });
      return { ...saved };
    },
    async deleteSource(id) {
      const at = sources.findIndex((s) => s.id === id);
      if (at >= 0) sources.splice(at, 1);
      changed({ kind: "source", id });
    },
    async trySource(given) {
      await wait(700);
      if (!given.config.target && given.kind !== "hacker_news" && given.kind !== "devpost")
        throw { kind: "other", message: "Give the full web address, starting with https://" };
      return {
        count: 14,
        titles: [
          "A first story from this source",
          "A second story, with a much longer title that goes on for a while",
          "A third",
        ],
      };
    },
    async getSettings() {
      await wait();
      return { ...settings };
    },
    async saveSettings(patch) {
      await wait();
      settings = { ...settings, ...patch };
      changed(...("profile" in patch ? [{ kind: "profile" as const }] : []), { kind: "settings" });
      return { ...settings };
    },
    async keyStatus() {
      return { ...keys };
    },
    async setKey(name, value) {
      await wait();
      keys[name] = value.trim() !== "";
      changed({ kind: "keys" });
    },
    modelsUi: models,
    async onDataChanged(listener) {
      dataListeners.add(listener);
      return () => dataListeners.delete(listener);
    },
    async onRun(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },

    async whatsappStatus() {
      return { ...link };
    },
    async whatsappLink() {
      await wait(500);
      Object.assign(link, { state: "pairing", code: sampleCode(), message: null });
      if (!params.has("pairing"))
        setTimeout(() => {
          Object.assign(link, { state: "connected", linked: true, code: null });
          if (!sources.some((src) => src.kind === "whatsapp"))
            sources.push(
              source("whatsapp", "WhatsApp", "", {
                enabled: false,
                everyMin: 15,
                itemCount: 0,
                lastOkMs: null,
              }),
            );
          chatChanged();
        }, 6000);
      return { ...link };
    },
    async whatsappUnlink() {
      await wait();
      Object.assign(link, { state: "off", linked: false, code: null, chats: 0, messages: 0 });
      const at = sources.findIndex((src) => src.kind === "whatsapp");
      if (at >= 0) {
        const gone = sources.splice(at, 1)[0];
        for (let i = items.length - 1; i >= 0; i--) if (items[i].sourceId === gone.id) items.splice(i, 1);
        changed({ kind: "source", id: gone.id });
      }
      return { ...link };
    },
    async whatsappMessages(chat) {
      await wait();
      return (chats[chat] ?? []).map((message) => ({ ...message }));
    },
    async whatsappSend(chat, text) {
      await wait(400);
      (chats[chat] ??= []).push({
        id: `s${Date.now()}`,
        senderName: "",
        tsMs: Date.now(),
        text,
        fromMe: true,
      });
      chatChanged();
    },
    async onWhatsApp(listener) {
      chatListeners.add(listener);
      return () => chatListeners.delete(listener);
    },
  };
}
