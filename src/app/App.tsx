import { useCallback, useEffect, useRef, useState } from "react";
import {
  CircleAlert,
  Inbox as InboxIcon,
  LibraryBig,
  Mail,
  Newspaper,
  Radar,
  RefreshCw,
  Rss,
  Search,
  Settings as Cog,
  Sparkles,
  Target,
  UsersRound,
  X,
} from "lucide-react";
import { api } from "../core/api";
import { useAssist } from "../core/assist";
import { say, useDigest, type ViewName } from "../core/digest";
import type { Item } from "../core/digest-types";
import { Inbox } from "./digest/Inbox";
import { Library } from "./digest/Library";
import { Opportunities } from "./digest/Opportunities";
import { Settings } from "./digest/Settings";
import { Sources } from "./digest/Sources";
import { Marks, StoryTitle } from "./digest/Story";
import { Today } from "./digest/Today";
import { keyOf } from "../core/listing";
import { keepPage } from "../core/page";
import { useMail } from "../core/store";
import { useUnsaved } from "../core/unsaved";
import { installTips } from "../design/tips";
import { AccountsDialog } from "./AccountsDialog";
import { AskBar } from "./assist/AskBar";
import { AssistPage } from "./assist/AssistPage";
import { Modal } from "./assist/Modal";
import { Reader } from "./Reader";
import { Sidebar } from "./Sidebar";
import { ThreadList } from "./ThreadList";

const REFRESH_EVERY = 60_000;

const VIEWS: [ViewName, string, typeof Mail][] = [
  ["today", "Today", Newspaper],
  ["inbox", "Inbox", InboxIcon],
  ["opportunities", "Opportunities", Target],
  ["library", "Library", LibraryBig],
  ["mail", "Mail", Mail],
  ["sources", "Sources", Rss],
];

export function App() {
  const ready = useMail((s) => s.ready);
  const accounts = useMail((s) => s.accounts);
  const openKey = useMail((s) => s.openKey);
  const refreshing = useMail((s) => s.refreshing);
  const notice = useMail((s) => s.notice);
  const query = useMail((s) => s.view.query);
  const view = useDigest((s) => s.view);
  const show = useDigest((s) => s.show);
  const run = useDigest((s) => s.run);
  // The digest views load again from scratch when another program wrote to the data.
  const outside = useDigest((s) => s.outside);
  // The Assistant's page lies over the chosen view; choosing a view puts it away.
  const assisting = useAssist((s) => s.open);
  useEffect(() => keepPage(assisting ? "assistant" : view), [assisting, view]);
  // An instruction being typed, or an undo that waits for a choice.
  useUnsaved(useAssist((s) => s.draft.trim() !== "" || s.conflicts.length > 0));
  const inMail = view === "mail" && !assisting;
  const go = (name: ViewName) => {
    useAssist.getState().close();
    show(name);
  };
  const [dialog, setDialog] = useState(false);
  const [search, setSearch] = useState("");
  const searchBox = useRef<HTMLInputElement>(null);
  // What another program asked to see: a story, or a setting on the Settings page.
  const [shownItem, setShownItem] = useState<Item | null>(null);
  const [setting, setSetting] = useState<string | null>(null);
  const settingShown = useCallback(() => setSetting(null), []);

  useEffect(() => installTips(), []);
  useEffect(() => {
    const take = () =>
      api.takeOpen().then((target) => {
        if (!target) return;
        const assist = useAssist.getState();
        if (target.what === "history") assist.show("changes");
        else if (target.what === "request") {
          // Far enough back that the request is on the page.
          useAssist.setState((s) => ({ limit: Math.max(s.limit, 500) }));
          assist.show("requests", Number(target.id));
          void useAssist.getState().load();
        } else if (target.what === "setting") {
          assist.close();
          setSetting(target.id);
          useDigest.getState().show("settings");
        } else if (target.item) {
          // Shown over the page: opening the conversation itself would mark it read in Gmail.
          setShownItem(target.item);
        }
      }, say);
    const stop = api.onOpen(() => void take());
    // Once it is listening, so that nothing asked for while the page loads is missed.
    void stop.then(take);
    return () => void stop.then((off) => off());
  }, []);
  useEffect(() => void useMail.getState().init(), []);
  useEffect(() => void useDigest.getState().init(), []);
  useEffect(() => void useAssist.getState().init(), []);
  useEffect(() => setSearch(query ?? ""), [query]);

  // New mail and changes made elsewhere: look again every minute while the window is visible,
  // and when it comes back into view.
  useEffect(() => {
    const look = () => document.visibilityState === "visible" && void useMail.getState().refresh();
    const timer = window.setInterval(look, REFRESH_EVERY);
    document.addEventListener("visibilitychange", look);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", look);
    };
  }, []);

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => useMail.getState().dismissNotice(), 7000);
    return () => window.clearTimeout(timer);
  }, [notice]);

  // Single-key shortcuts, when no field or dialog has the keyboard.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement;
      if (e.ctrlKey || e.altKey || e.metaKey || el.closest("input, textarea, select, dialog")) return;
      if (useDigest.getState().view !== "mail" || useAssist.getState().open) return;
      const s = useMail.getState();
      if (e.key === "/") {
        e.preventDefault();
        searchBox.current?.focus();
        return;
      }
      if (e.key === "Escape") {
        s.close();
        return;
      }
      const thread = s.threads.find((t) => keyOf(t) === s.openKey);
      if (!thread || s.readOnly) return;
      const key = e.key.toLowerCase();
      if (key === "e" && s.view.label === "INBOX") void s.act(thread, "archive");
      else if (e.key === "Delete") void s.act(thread, "trash");
      else if (key === "s") void s.act(thread, thread.starred ? "unstar" : "star");
      else if (key === "u") void s.act(thread, thread.unread ? "mark_read" : "mark_unread");
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    const s = useMail.getState();
    const text = search.trim();
    void s.setView(
      text
        ? { account: s.view.account, label: null, query: text }
        : { account: s.view.account, label: "INBOX", query: null },
    );
  };
  const clear = () => {
    setSearch("");
    const s = useMail.getState();
    if (s.view.query) void s.setView({ account: s.view.account, label: "INBOX", query: null });
    searchBox.current?.focus();
  };

  const hasAccounts = accounts.length > 0;

  return (
    <div className="workspace">
      <header className="topbar glass">
        <div className="brand">
          <span className="brand-icon">
            <Radar size={20} />
          </span>
          <h1>Envoy</h1>
        </div>
        <nav className="views" aria-label="Views">
          {VIEWS.map(([name, label, Icon]) => (
            <button
              key={name}
              aria-current={!assisting && view === name}
              aria-label={label}
              data-tip={label}
              onClick={() => go(name)}
            >
              <Icon size={16} />
              <span>{label}</span>
            </button>
          ))}
          <button
            aria-current={assisting}
            aria-label="Assistant"
            data-tip="Assistant: requests and changes"
            onClick={() => useAssist.getState().show()}
          >
            <Sparkles size={16} />
            <span>Assistant</span>
          </button>
        </nav>
        {inMail && hasAccounts && (
          <form className="search" role="search" onSubmit={submit}>
            <Search size={16} />
            <input
              ref={searchBox}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search mail"
              aria-label="Search mail"
              data-tip="Search with Gmail terms, for example from:ada has:attachment (/)"
            />
            {search && (
              <button type="button" className="icon-btn clear" aria-label="Clear search" onClick={clear}>
                <X size={15} />
              </button>
            )}
          </form>
        )}
        <div className="top-actions">
          {run.running && (
            <span className="run-chip" role="status">
              <span className="spinner" />
              <span>{run.detail || "Working"}</span>
            </span>
          )}
          {inMail && hasAccounts && (
            <button
              className="icon-btn"
              aria-label="Check for new mail"
              data-tip="Check for new mail"
              disabled={refreshing}
              onClick={() => void useMail.getState().refresh()}
            >
              <RefreshCw size={17} className={refreshing ? "spin" : undefined} />
            </button>
          )}
          {inMail && (
            <button className="btn" onClick={() => setDialog(true)}>
              <UsersRound size={16} />
              Accounts
            </button>
          )}
          <button
            className="icon-btn"
            aria-label="Settings"
            aria-current={!assisting && view === "settings"}
            data-tip="Settings"
            onClick={() => go("settings")}
          >
            <Cog size={17} />
          </button>
        </div>
      </header>

      <AskBar />

      {assisting ? (
        <AssistPage />
      ) : view === "today" ? (
        <Today key={outside} />
      ) : view === "inbox" ? (
        <Inbox key={outside} />
      ) : view === "opportunities" ? (
        <Opportunities key={outside} />
      ) : view === "library" ? (
        <Library key={outside} />
      ) : view === "sources" ? (
        <Sources key={outside} />
      ) : view === "settings" ? (
        <Settings onAccounts={() => setDialog(true)} reveal={setting} onRevealed={settingShown} />
      ) : !ready ? (
        <main className="layout setup" />
      ) : hasAccounts ? (
        <main className="layout" data-open={openKey !== null}>
          <Sidebar />
          <ThreadList onSignIn={() => setDialog(true)} />
          <Reader />
        </main>
      ) : (
        <main className="layout setup">
          <section className="pane glass">
            <div className="empty">
              <Mail size={34} />
              <h2>Your Gmail accounts, read here</h2>
              <p>
                Connect each account once by signing in with Google. Your mail stays with Google, and sign-in
                details are kept in Windows Credential Manager. Mail reaches the brief only for accounts you
                switch on under Sources.
              </p>
              <button className="btn primary" onClick={() => setDialog(true)}>
                Connect Gmail
              </button>
            </div>
          </section>
        </main>
      )}

      <AccountsDialog open={dialog} onClose={() => setDialog(false)} />

      {shownItem && (
        <Modal key={shownItem.id} title={shownItem.sourceName} onClose={() => setShownItem(null)}>
          {(close) => (
            <>
              <StoryTitle title={shownItem.title || "(no title)"} url={shownItem.url} />
              <p className="dialog-text">{shownItem.summary || shownItem.excerpt}</p>
              <div className="dialog-foot">
                <Marks item={shownItem} />
                <button type="button" className="btn primary" autoFocus onClick={close}>
                  Close
                </button>
              </div>
            </>
          )}
        </Modal>
      )}

      {notice && (
        <div className="notice glass" role="alert">
          <CircleAlert className="icon" size={17} />
          <p>{notice}</p>
          <button
            className="icon-btn"
            aria-label="Dismiss"
            onClick={() => useMail.getState().dismissNotice()}
          >
            <X size={16} />
          </button>
        </div>
      )}
    </div>
  );
}
