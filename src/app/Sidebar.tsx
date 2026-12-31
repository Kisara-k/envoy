import { CircleAlert, Tag } from "lucide-react";
import { useMail } from "../core/store";
import { toneOf } from "../design/tones";
import { FOLDERS } from "./folders";

export function Sidebar() {
  const accounts = useMail((s) => s.accounts);
  const mailboxes = useMail((s) => s.mailboxes);
  const view = useMail((s) => s.view);
  const setView = useMail((s) => s.setView);

  const unread = (id: string) => mailboxes[id]?.inboxUnread ?? 0;
  const total = accounts.reduce((sum, a) => sum + unread(a.id), 0);
  const labels = view.account ? (mailboxes[view.account]?.labels.filter((l) => !l.system) ?? []) : [];
  const folder = view.query ? undefined : view.label;

  return (
    <nav className="pane card flush sidebar" aria-label="Mailboxes">
      <div className="nav-group glide">
        <p className="nav-title">Accounts</p>
        <button
          className="nav-item"
          aria-current={view.account === null ? "page" : undefined}
          onClick={() => void setView({ account: null, label: "INBOX", query: null })}
        >
          <span className="dot all" />
          <span className="nav-label truncate">All accounts</span>
          {total > 0 && <span className="nav-count">{total}</span>}
        </button>
        {accounts.map((a) => (
          <button
            key={a.id}
            className="nav-item"
            aria-current={view.account === a.id ? "page" : undefined}
            data-tooltip={a.email}
            onClick={() => void setView({ account: a.id, label: "INBOX", query: null })}
          >
            <span className="dot" style={{ background: toneOf(accounts, a.id) }} />
            <span className="nav-label truncate">{a.email}</span>
            {a.needsSignIn ? (
              <CircleAlert className="icon nav-warn" size={15} aria-label="Needs sign-in" />
            ) : (
              unread(a.id) > 0 && <span className="nav-count">{unread(a.id)}</span>
            )}
          </button>
        ))}
      </div>

      <div className="nav-group glide">
        <p className="nav-title">Folders</p>
        {FOLDERS.map((f) => (
          <button
            key={f.name}
            className="nav-item"
            aria-current={!view.query && folder === f.label ? "page" : undefined}
            onClick={() => void setView({ account: view.account, label: f.label, query: null })}
          >
            <f.icon className="icon" size={16} />
            <span className="nav-label truncate">{f.name}</span>
          </button>
        ))}
      </div>

      {labels.length > 0 && (
        <div className="nav-group glide">
          <p className="nav-title">Labels</p>
          {labels.map((l) => (
            <button
              key={l.id}
              className="nav-item"
              aria-current={!view.query && view.label === l.id ? "page" : undefined}
              onClick={() => void setView({ account: view.account, label: l.id, query: null })}
            >
              <Tag className="icon" size={16} />
              <span className="nav-label truncate">{l.name}</span>
            </button>
          ))}
        </div>
      )}
    </nav>
  );
}
