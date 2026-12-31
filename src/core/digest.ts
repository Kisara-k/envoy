// What the views outside mail share: which view is showing, the overview, and the state of runs.
import { useEffect, useRef, useState } from "react";
import { create } from "zustand";
import { toast } from "../theme-kit/ui/toast";
import { api } from "./api";
import type {
  Item,
  ItemFilter,
  ListName,
  Mark,
  Overview,
  RunStatus,
  RunWhat,
  ViewFilter,
  ViewList,
} from "./digest-types";
import { useMail } from "./store";
import { messageOf } from "./types";
import { undoWith } from "./undo";

export const VIEW_NAMES = [
  "today",
  "inbox",
  "opportunities",
  "library",
  "mail",
  "sources",
  "settings",
] as const;
export type ViewName = (typeof VIEW_NAMES)[number];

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
    const was = item.mark;
    const next = item.mark === mark ? "none" : mark;
    try {
      await api.markItem(item.id, next);
      item.mark = next;
      set((s) => ({ version: s.version + 1 }));
      // Lists leave dismissed stories out, so this is the way back to one.
      if (next === "dismissed")
        toast("Story dismissed", "success", {
          undo: undoWith(async () => {
            await api.markItem(item.id, was);
            item.mark = was;
            set((s) => ({ version: s.version + 1 }));
          }),
        });
    } catch (error) {
      say(error);
    }
  },
}));

/**
 * The list of a view under its saved filter, `pages` pages of `list.limit`. It loads again after any
 * change and keeps what is shown meanwhile; when the view's own choice changes it starts over.
 */
export function useList(name: ListName, list: ItemFilter & { limit: number }, pages = 1) {
  const version = useDigest((s) => s.version);
  const key = JSON.stringify(list);
  const [filter, setFilter] = useState<ViewFilter | null>(null);
  const [loaded, setLoaded] = useState<(ViewList & { key: string; more: boolean }) | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [attempt, setAttempt] = useState(0);
  const request = useRef(0);

  useEffect(() => {
    const mine = ++request.current;
    const current = () => mine === request.current;
    const load = async () => {
      setLoading(true);
      setFailed(null);
      try {
        // The filter first: its line and Clear are there while a condition is still being checked.
        const saved = await api.viewFilter(name);
        if (!current()) return;
        setFilter(saved);
        const items: Item[] = [];
        let page: ViewList;
        let at = 0;
        do {
          page = await api.view(name, { ...list, offset: at * list.limit });
          if (!current()) return;
          items.push(...page.items);
          at++;
        } while (at < pages && page.items.length === list.limit);
        setLoaded({ ...page, items, key, more: page.items.length === list.limit });
      } catch (error) {
        if (current()) setFailed(messageOf(error));
      }
      if (current()) setLoading(false);
    };
    void load();
    // `key` stands for `list`.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [name, key, pages, version, attempt]);

  return {
    filter,
    result: loaded?.key === key ? loaded : null,
    loading,
    failed,
    retry: () => setAttempt((a) => a + 1),
    clear: () =>
      void api
        .setView(name, null)
        .then(
          () => toast("Filter cleared", "success", { undo: undoWith(() => api.setView(name, filter)) }),
          say,
        ),
  };
}
