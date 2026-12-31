// Sample requests and recorded changes for working on the interface in a browser. Loaded only by
// the dev server (see api.ts). `?empty` has none; `?trouble` makes an undo ask which to keep and
// report what it could not undo; `?broken` fails to load.
import type { AssistApi, ChangeEntry, ProfileVersion, RequestView, Undone } from "./assist-types";

const MINUTE = 60_000;
const ERASED = "The recorded text was erased for good, so this cannot be undone.";
const wait = (ms = 160) => new Promise((r) => setTimeout(r, ms));

export function sampleAssist(): AssistApi {
  const params = new URLSearchParams(location.search);
  const empty = params.has("empty");
  const trouble = params.has("trouble");
  const now = Date.now();
  const at = (minutesAgo: number) => new Date(now - minutesAgo * MINUTE).toISOString();

  const request = (
    id: number,
    text: string,
    minutesAgo: number,
    more: Partial<RequestView>,
  ): RequestView => ({
    id,
    text,
    userWords: text,
    origin: "owner",
    followUps: [],
    state: "done",
    progress: [],
    stepsDone: 0,
    summary: null,
    answer: null,
    question: null,
    error: null,
    journal: null,
    changes: 0,
    undone: 0,
    erased: 0,
    created: at(minutesAgo),
    updated: at(minutesAgo),
    ...more,
  });

  let requests: RequestView[] = empty
    ? []
    : [
        request(8, "Judge today's new stories again with the Deep preset", 1, {
          state: "working",
          progress: ["Read 37 new stories", "Judged 20 of 37 stories"],
          stepsDone: 3,
          journal: 108,
        }),
        request(7, "Add the Hugging Face blog", 2, { state: "waiting" }),
        request(6, "Clean up the sources I do not read", 6, {
          state: "needs_approval",
          progress: ["Looked at 10 sources", "Found 4 with no story worth showing in four weeks"],
          stepsDone: 2,
          question: {
            id: "q1",
            kind: "approval",
            text: "Remove 4 sources and the stories collected from them? Undo brings the stories back for seven days, after that only the sources.\n- Hacker News front page\n- Research accounts list\n- r/LocalLLaMA\n- Devpost hackathons",
            options: [],
          },
        }),
        request(5, "Follow the events page of my university", 18, {
          state: "needs_answer",
          origin: "agent:Helper",
          question: {
            id: "q1",
            kind: "choice",
            text: "Which page should Envoy watch?",
            options: ["IEEE student branch events", "Faculty notice board"],
          },
        }),
        request(4, "What did I miss while I was away?", 55, {
          summary: "Listed what arrived since Saturday evening.",
          answer:
            "Two messages need you: Priya asks whether you can take the 9:00 demo slot, and your supervisor asks you to confirm Thursday's review.\n\nOne deadline is close: the Open Agents Challenge closes in five days.",
        }),
        request(3, "Drop the noisy feeds", 130, {
          summary: "Switched off the two sources where most stories were not worth showing.",
          followUps: [],
          stepsDone: 3,
          journal: 103,
          changes: 2,
        }),
        request(2, "Move the brief to 7 and write it now", 320, {
          state: "stopped",
          progress: ["Moved the brief time to 07:00"],
          stepsDone: 1,
          error: { kind: "offline", message: "Could not reach Claude. Try again later." },
          journal: 102,
          changes: 1,
        }),
        request(1, "Collect everything again", 1500, {
          state: "stopped",
          error: { kind: "cancelled", message: "You stopped it." },
        }),
      ];

  const source = (name: string, enabled: boolean, target: string) =>
    JSON.stringify({ kind: "feed", name, config: { target }, laneHint: null, enabled, everyMin: 180 });
  const settings = (briefTime: string) => JSON.stringify({ briefTime, readOnly: true, notify: true });
  const profile = [
    "Final-year computer science student. I build AI agents and tools that run on my own machine.\nI care about: local models, agent tooling, desktop automation, developer tools, real-time graphics.\nI do not care about: funding news, crypto, generic productivity tips.",
    "Final-year computer science student. I build AI agents and tools that run on my own machine.\nI care about: local models, agent tooling, developer tools.\nI do not care about: funding news, crypto.",
    "Computer science student interested in AI.",
  ];

  const change = (
    id: number,
    minutesAgo: number,
    what: string,
    more: Partial<ChangeEntry> = {},
  ): ChangeEntry => ({
    id,
    request: id,
    at: at(minutesAgo),
    origin: "owner",
    label: what,
    target: { kind: "settings", id: "" },
    what,
    before: null,
    after: null,
    undoes: null,
    undoneBy: null,
    erased: false,
    undoable: true,
    undoNote: null,
    ...more,
  });
  const byRequest = (request: number, label: string): Partial<ChangeEntry> => ({
    request,
    label,
    origin: "assistant",
  });

  const changes: ChangeEntry[] = empty
    ? []
    : [
        change(16, 12, 'Changed the story "A terminal agent harness in 900 lines": mark', {
          target: { kind: "item", id: "31" },
          before: JSON.stringify({ mark: "none" }),
          after: JSON.stringify({ mark: "saved" }),
        }),
        change(15, 130, 'Switched off the source "Meridian Labs research blog"', {
          ...byRequest(103, "Drop the noisy feeds"),
          target: { kind: "source", id: "2" },
          before: source("Meridian Labs research blog", true, "https://meridian.example/feed.xml"),
          after: source("Meridian Labs research blog", false, "https://meridian.example/feed.xml"),
        }),
        change(14, 130, 'Switched off the source "The Local Inference Letter"', {
          ...byRequest(103, "Drop the noisy feeds"),
          target: { kind: "source", id: "3" },
          before: source("The Local Inference Letter", true, "https://letter.example/rss"),
          after: source("The Local Inference Letter", false, "https://letter.example/rss"),
        }),
        change(13, 320, "Changed settings: brief time", {
          ...byRequest(102, "Move the brief to 7 and write it now"),
          before: settings("07:30"),
          after: settings("07:00"),
        }),
        change(12, 1450, "Edited the profile", {
          target: { kind: "profile", id: "" },
          before: profile[1],
          after: profile[0],
        }),
        change(11, 1600, "Set the filter of the opportunities view", {
          target: { kind: "view", id: "opportunities" },
          after: JSON.stringify({ condition: "I can enter alone", deadlineWithinDays: 14 }),
        }),
        change(10, 1700, 'Removed the source "Startup Funding Daily"', {
          target: { kind: "source", id: "12" },
          before: source("Startup Funding Daily", true, "https://funding.example/feed"),
          undoNote: "Its stories are kept for seven days. After that, undo brings back only the source.",
        }),
        change(9, 2900, 'Added the source "Devpost hackathons"', {
          target: { kind: "source", id: "6" },
          erased: true,
          undoable: false,
          undoNote: ERASED,
        }),
        change(8, 4300, "Edited the profile", {
          target: { kind: "profile", id: "" },
          before: profile[2],
          after: profile[1],
        }),
      ];

  const version = (change: number, minutesAgo: number, content: string): ProfileVersion => ({
    change,
    at: at(minutesAgo),
    origin: "owner",
    label: "Edited the profile",
    content,
    erased: false,
  });
  const versions = empty ? [] : [version(12, 1450, profile[0]), version(8, 4300, profile[1])];

  const listeners = new Set<(id: number) => void>();
  const tell = (id: number) => listeners.forEach((l) => l(id));
  const broken = () => {
    if (params.has("broken"))
      throw { kind: "store", message: "The saved requests failed: the database is busy" };
  };
  const update = (id: number, more: Partial<RequestView>) => {
    requests = requests.map((r) => (r.id === id ? { ...r, ...more, updated: new Date().toISOString() } : r));
    tell(id);
    return { ...requests.find((r) => r.id === id)! };
  };
  const later = (ms: number, id: number, more: Partial<RequestView>) =>
    setTimeout(() => {
      // Stopped meanwhile: nothing more happens to it.
      if (requests.find((r) => r.id === id)?.state !== "stopped") update(id, more);
    }, ms);
  const carryOn = (id: number) => {
    later(600, id, { state: "working", progress: ["Read the sources"] });
    later(2600, id, { state: "done", summary: "Done. This is sample data, so nothing really changed." });
  };

  let undo = 100;
  const takeBack = async (ids: number[]): Promise<Undone> => {
    await wait();
    const targets = changes.filter((c) => ids.includes(c.id) && c.undoable);
    const clash = trouble ? targets.find((c) => c.target.kind === "settings") : undefined;
    const take = targets.filter((c) => c !== clash);
    for (const c of take) Object.assign(c, { undoneBy: ++undo, undoable: false, undoNote: null });
    requests = requests.map((r) => ({
      ...r,
      undone: r.journal === null ? 0 : changes.filter((c) => c.request === r.journal && c.undoneBy).length,
    }));
    return {
      request: ++undo,
      undone: take.map((c) => c.id),
      conflicts: clash
        ? [
            {
              change: clash.id,
              target: clash.target,
              current: settings("08:15"),
              wanted: clash.before,
            },
          ]
        : [],
      failed: trouble
        ? [{ change: 0, message: "That story is no longer kept, so this cannot be undone." }]
        : [],
      notes: [],
    };
  };

  return {
    async assistRequests(limit) {
      await wait();
      broken();
      return requests.slice(0, limit).map((r) => ({ ...r }));
    },
    async assistSubmit(text) {
      await wait();
      const made = request(Math.max(0, ...requests.map((r) => r.id)) + 1, text, 0, { state: "waiting" });
      requests = [
        { ...made, created: new Date().toISOString(), updated: new Date().toISOString() },
        ...requests,
      ];
      tell(made.id);
      carryOn(made.id);
      return made;
    },
    async assistFollowUp(id, text) {
      await wait();
      const found = requests.find((r) => r.id === id)!;
      const finished = found.state === "done" || found.state === "stopped";
      const next = update(id, {
        followUps: [
          ...found.followUps,
          { text, userWords: text, origin: "owner", at: new Date().toISOString() },
        ],
        ...(finished ? { state: "waiting" as const, error: null } : {}),
      });
      if (finished) carryOn(id);
      return next;
    },
    async assistAnswer(id) {
      await wait();
      const next = update(id, { state: "waiting", question: null });
      carryOn(id);
      return next;
    },
    async assistCancel(id) {
      await wait();
      return update(id, {
        state: "stopped",
        question: null,
        error: { kind: "cancelled", message: "You stopped it." },
      });
    },
    async assistResume(id) {
      await wait();
      const next = update(id, { state: "waiting", error: null });
      carryOn(id);
      return next;
    },
    async historyChanges(query) {
      await wait();
      broken();
      return changes
        .filter((c) => query.request === undefined || c.request === query.request)
        .filter(
          (c) => !query.target || (c.target.kind === query.target.kind && c.target.id === query.target.id),
        )
        .slice(0, query.limit ?? changes.length)
        .map((c) => ({ ...c }));
    },
    async historyProfileVersions() {
      await wait();
      broken();
      return [...versions];
    },
    historyUndoChange: (id) => takeBack([id]),
    historyUndoSome: (ids) => takeBack(ids),
    historyUndoRequest: (id) => takeBack(changes.filter((c) => c.request === id).map((c) => c.id)),
    async historyResolve(conflict, keep) {
      await wait();
      const found = changes.find((c) => c.id === conflict.change);
      if (found && keep === "wanted")
        Object.assign(found, { undoneBy: ++undo, undoable: false, undoNote: null });
      return [];
    },
    async historyRestoreProfile(change) {
      await wait();
      const old = versions.find((v) => v.change === change)!;
      versions.unshift({
        ...old,
        change: ++undo,
        at: new Date().toISOString(),
        label: "Restored the profile",
      });
      return { request: ++undo, undone: [], conflicts: [], failed: [], notes: [] };
    },
    async historyErase(change) {
      await wait();
      const found = changes.find((c) => c.id === change);
      if (found)
        Object.assign(found, { erased: true, before: null, after: null, undoable: false, undoNote: ERASED });
      requests = requests.map((r) => ({
        ...r,
        erased:
          r.journal === null
            ? 0
            : changes.filter((c) => c.request === r.journal && c.erased && c.undoneBy === null).length,
      }));
    },
    async onRequests(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}
