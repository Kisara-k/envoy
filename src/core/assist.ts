// Requests to the Assistant and what was done with them: what the ask bar and the Assistant page
// share. The page is shown over whatever view is chosen, so that the views need not know of it.
import { create } from "zustand";
import { api } from "./api";
import type { Conflict, Keep, RequestView, Undone } from "./assist-types";
import { say } from "./digest";
import { messageOf } from "./types";

export type AssistTab = "requests" | "changes" | "profile";

const PAGE = 20;

/** What an undo or a restore did, for the owner. */
export interface Report {
  title: string;
  lines: string[];
}

interface State {
  open: boolean;
  tab: AssistTab;
  requests: RequestView[] | null;
  requestsError: string | null;
  limit: number;
  /** Goes up when a request or the record of changes may be different. */
  version: number;
  draft: string;
  sending: boolean;
  /** An undo, restore or erase is under way. */
  busy: boolean;
  report: Report | null;
  /** Changed again since: the owner says which to keep. */
  conflicts: Conflict[];
  /** A request the page should bring into view. */
  reveal: number | null;

  init(): Promise<void>;
  show(tab?: AssistTab, reveal?: number): void;
  close(): void;
  load(): Promise<void>;
  older(): void;
  send(): Promise<void>;
  /** Runs a command on a request or the record and loads again. False when it failed. */
  act(command: () => Promise<unknown>): Promise<boolean>;
  undo(command: () => Promise<Undone>, done?: string): Promise<void>;
  keep(keep: Keep): Promise<void>;
}

export const needsOwner = (r: RequestView) => r.state === "needs_answer" || r.state === "needs_approval";

export function reportOf(outcome: Undone, done?: string): Report {
  const count = outcome.undone.length;
  const title =
    done ?? (count === 0 ? "Nothing was undone." : count === 1 ? "Undone." : `${count} changes undone.`);
  return { title, lines: [...outcome.failed.map((f) => f.message), ...outcome.notes] };
}

let asked = 0;

export const useAssist = create<State>((set, get) => ({
  open: false,
  tab: "requests",
  requests: null,
  requestsError: null,
  limit: PAGE,
  version: 0,
  draft: "",
  sending: false,
  busy: false,
  report: null,
  conflicts: [],
  reveal: null,

  async init() {
    void api.onRequests(() => {
      set((s) => ({ version: s.version + 1 }));
      void get().load();
    });
    await get().load();
  },
  show(tab, reveal) {
    set({ open: true, tab: tab ?? get().tab, reveal: reveal ?? null });
  },
  close() {
    set({ open: false, report: null, reveal: null });
  },
  async load() {
    const mine = ++asked;
    try {
      const requests = await api.assistRequests(get().limit);
      if (mine === asked) set({ requests, requestsError: null });
    } catch (error) {
      if (mine === asked) set({ requestsError: messageOf(error) });
    }
  },
  older() {
    set((s) => ({ limit: s.limit + PAGE }));
    void get().load();
  },
  async send() {
    const text = get().draft.trim();
    if (!text || get().sending) return;
    set({ sending: true });
    try {
      await api.assistSubmit(text);
      set({ draft: "", open: true, tab: "requests", reveal: null });
    } catch (error) {
      say(error);
    }
    await get().load();
    set({ sending: false });
  },
  async act(command) {
    let ok = true;
    try {
      await command();
    } catch (error) {
      ok = false;
      say(error);
    }
    set((s) => ({ version: s.version + 1 }));
    await get().load();
    return ok;
  },
  async undo(command, done) {
    if (get().busy) return;
    set({ busy: true, report: null });
    await get().act(async () => {
      const outcome = await command();
      set({ report: reportOf(outcome, done), conflicts: outcome.conflicts });
    });
    set({ busy: false });
  },
  async keep(keep) {
    const [conflict, ...rest] = get().conflicts;
    if (!conflict || get().busy) return;
    set({ busy: true });
    const ok = await get().act(async () => {
      const notes = await api.historyResolve(conflict, keep);
      const title = keep === "wanted" ? "Put back." : "Left as it is.";
      set({ report: { title, lines: notes } });
    });
    set({ busy: false, conflicts: ok ? rest : [] });
  },
}));
