import { useEffect, useRef, useState } from "react";
import { CircleAlert, Mail, RefreshCw, Search, UsersRound, X } from "lucide-react";
import { keyOf } from "../core/listing";
import { useMail } from "../core/store";
import { installTips } from "../design/tips";
import { AccountsDialog } from "./AccountsDialog";
import { Reader } from "./Reader";
import { Sidebar } from "./Sidebar";
import { ThreadList } from "./ThreadList";

const REFRESH_EVERY = 60_000;

export function App() {
  const ready = useMail((s) => s.ready);
  const accounts = useMail((s) => s.accounts);
  const openKey = useMail((s) => s.openKey);
  const refreshing = useMail((s) => s.refreshing);
  const notice = useMail((s) => s.notice);
  const query = useMail((s) => s.view.query);
  const [dialog, setDialog] = useState(false);
  const [search, setSearch] = useState("");
  const searchBox = useRef<HTMLInputElement>(null);

  useEffect(() => installTips(), []);
  useEffect(() => void useMail.getState().init(), []);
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
      if (e.ctrlKey || e.altKey || e.metaKey || el.closest("input, textarea, dialog")) return;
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
      if (!thread) return;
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
            <Mail size={20} />
          </span>
          <h1>Mailroom</h1>
        </div>
        {hasAccounts && (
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
          {hasAccounts && (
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
          <button className="btn" onClick={() => setDialog(true)}>
            <UsersRound size={16} />
            Accounts
          </button>
        </div>
      </header>

      {!ready ? (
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
              <h2>All your Gmail accounts in one place</h2>
              <p>
                Connect each account once by signing in with Google. Your mail stays with Google, and sign-in
                details are kept in Windows Credential Manager.
              </p>
              <button className="btn primary" onClick={() => setDialog(true)}>
                Connect Gmail
              </button>
            </div>
          </section>
        </main>
      )}

      <AccountsDialog open={dialog} onClose={() => setDialog(false)} />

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
