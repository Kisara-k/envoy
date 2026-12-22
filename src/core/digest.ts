// What the views outside mail share: which view is showing, the overview, and the state of runs.
import { create } from "zustand";
import { api } from "./api";
import type { Item, Mark, Overview, RunStatus, RunWhat } from "./digest-types";
import { useMail } from "./store";
import { messageOf } from "./types";

export type ViewName = "today" | "inbox" | "opportunities" | "library" | "mail" | "sources" | "settings";

interface State {
  view: ViewName;
  overview: Overview | null;
  run: RunStatus;
  /** Goes up whenever stories may have changed, so that lists load again. */
  version: number;
  /** Goes up when settings, the profile or the stored keys may have changed. */
  settingsVersion: number;
  /** Goes up when another program wrote to Envoy's data, so that views start over. */
  outside: number;

  init(): Promise<void>;
  show(view: ViewName): void;
  reload(): Promise<void>;
  start(what: RunWhat): Promise<void>;
  mark(item: Item, mark: Mark): Promise<void>;
}

export const say = (error: unknown) => useMail.setState({ notice: messageOf(error) });

export const useDigest = create<State>((set, get) => ({
  view: "today",
  overview: null,
  run: { running: false, step: "", detail: "", last: null },
  version: 0,
  settingsVersion: 0,
  outside: 0,

  async init() {
    void api.onDataChanged((changed) => {
      const has = (...kinds: string[]) => changed.some((c) => kinds.includes(c.kind));
      if (has("settings", "profile", "keys", "everything")) {
        set((s) => ({ settingsVersion: s.settingsVersion + 1 }));
        api.getSettings().then((s) => useMail.setState({ readOnly: s.readOnly }), say);
      }
      if (has("everything")) set((s) => ({ outside: s.outside + 1 }));
      void get().reload();
    });
    void api.onRun((run) => {
      const was = get().run.running;
      set({ run });
      // A run that just ended, whoever started it, may have brought stories or a brief.
      if (was && !run.running) void get().reload();
    });
    await get().reload();
  },
  show(view) {
    set({ view });
  },
  async reload() {
    try {
      const overview = await api.overview();
      set((s) => ({ overview, run: s.run.running ? s.run : overview.status, version: s.version + 1 }));
    } catch (error) {
      say(error);
    }
  },
  async start(what) {
    if (get().run.running) return;
    set((s) => ({ run: { ...s.run, running: true, step: "collecting", detail: "Starting" } }));
    try {
      const report = await api.runNow(what);
      if (report.note && !report.briefMade) say(report.note);
    } catch (error) {
      say(error);
    }
    set((s) => ({ run: { ...s.run, running: false, step: "", detail: "" } }));
    await get().reload();
  },
  async mark(item, mark) {
    const next = item.mark === mark ? "none" : mark;
    try {
      await api.markItem(item.id, next);
      item.mark = next;
      set((s) => ({ version: s.version + 1 }));
    } catch (error) {
      say(error);
    }
  },
}));
