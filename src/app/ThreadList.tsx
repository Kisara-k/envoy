import { Archive, CircleAlert, Inbox, Mail, MailOpen, Star, Trash2 } from "lucide-react";
import { shortDate, senderLine } from "../core/format";
import { keyOf } from "../core/listing";
import { useMail } from "../core/store";
import type { ThreadSummary } from "../core/types";
import { shortName, toneOf } from "../design/tones";
import { titleOf } from "./folders";

export function ThreadList({ onSignIn }: { onSignIn: () => void }) {
  const s = useMail();
  const account = s.accounts.find((a) => a.id === s.view.account);
  const labelName = s.view.account
    ? s.mailboxes[s.view.account]?.labels.find((l) => l.id === s.view.label)?.name
    : undefined;
  const offline = s.errors.some((e) => e.kind === "offline");
  const signIn = s.errors.filter((e) => e.kind === "needs_sign_in");
  const other = s.errors.filter((e) => e.kind !== "offline" && e.kind !== "needs_sign_in");

  // Arrow keys move between rows, as in a list.
  const onKeyDown = (e: React.KeyboardEvent<HTMLOListElement>) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    const rows = [...e.currentTarget.querySelectorAll<HTMLElement>(".row-main")];
    const at = rows.indexOf(document.activeElement as HTMLElement);
    const next = rows[Math.min(rows.length - 1, Math.max(0, at + (e.key === "ArrowDown" ? 1 : -1)))];
    if (next) {
      e.preventDefault();
      next.focus();
    }
  };

  return (
    <section className="pane card list" aria-label="Conversations">
      <header className="list-head">
        <h2>{titleOf(s.view, labelName)}</h2>
        <p>{account ? account.email : "All accounts"}</p>
      </header>

      {offline && (
        <div className="banner" role="status">
          <CircleAlert className="icon" size={16} />
          <p>
            {s.stale
              ? "Google could not be reached. This is the last list that loaded."
              : "Google could not be reached."}
          </p>
          <button className="btn" onClick={() => void s.refresh()}>
            Try again
          </button>
        </div>
      )}
      {signIn.length > 0 && (
        <div className="banner" role="status">
          <CircleAlert className="icon" size={16} />
          <p>
            {signIn.length === 1
              ? `${signIn[0].accountId} needs to sign in again.`
              : `${signIn.length} accounts need to sign in again.`}
          </p>
          <button className="btn" onClick={onSignIn}>
            Sign in
          </button>
        </div>
      )}
      {other.map((e) => (
        <div className="banner" role="status" key={e.accountId}>
          <CircleAlert className="icon" size={16} />
          <p>
            {e.accountId}: {e.message}
          </p>
        </div>
      ))}

      {s.list === "loading" ? (
        <div className="rows" aria-busy="true">
          {Array.from({ length: 9 }, (_, i) => (
            <div className="skeleton" key={i}>
              <i />
              <i />
            </div>
          ))}
        </div>
      ) : s.threads.length === 0 ? (
        <div className="empty">
          <Inbox size={30} />
          <h2>{s.view.query ? "No conversations match" : "Nothing here"}</h2>
          <p>
            {s.view.query
              ? "Try fewer words, or Gmail search terms such as from:ada or has:attachment."
              : "New mail for this folder will appear here."}
          </p>
        </div>
      ) : (
        <ol className="rows" onKeyDown={onKeyDown}>
          {s.threads.map((t) => (
            <Row key={keyOf(t)} thread={t} />
          ))}
          {s.cursor ? (
            <li className="more">
              <button className="btn" disabled={s.loadingMore} onClick={() => void s.loadMore()}>
                {s.loadingMore ? "Loading" : "Show older"}
              </button>
            </li>
          ) : (
            s.threads.length > 12 && <li className="list-note">That is everything.</li>
          )}
        </ol>
      )}
    </section>
  );
}

function Row({ thread: t }: { thread: ThreadSummary }) {
  const accounts = useMail((s) => s.accounts);
  const allAccounts = useMail((s) => s.view.account === null);
  const inInbox = useMail((s) => s.view.label === "INBOX");
  const inBin = useMail((s) => s.view.label === "TRASH");
  const current = useMail((s) => s.openKey === keyOf(t));
  const readOnly = useMail((s) => s.readOnly);
  const open = useMail((s) => s.open);
  const act = useMail((s) => s.act);

  return (
    <li className={t.unread ? "thread unread" : "thread"} aria-current={current}>
      <button className="row-main" onClick={() => void open(t)}>
        <span className="unread-dot" />
        <span className="row-lines">
          <span className="row-top">
            <span className="row-from">{senderLine(t.senders)}</span>
            {t.messageCount > 1 && <span className="row-count">{t.messageCount}</span>}
            {t.starred && <Star className="icon row-star" size={12} aria-label="Starred" />}
            <span className="row-date">{shortDate(t.dateMs)}</span>
          </span>
          <span className="row-bottom">
            <span className="row-text">
              <span className="row-subject">{t.subject}</span>
              {t.snippet}
            </span>
            {allAccounts && (
              <span className="badge tag">
                <span
                  className="dot"
                  style={{ "--tone": toneOf(accounts, t.accountId) } as React.CSSProperties}
                />
                <span>{shortName(t.accountId)}</span>
              </span>
            )}
          </span>
        </span>
        {t.unread && <span className="sr-only">Unread</span>}
      </button>
      {!readOnly && (
        <div className="row-actions">
          <button
            className="btn ghost icon"
            aria-pressed={t.starred}
            aria-label={t.starred ? "Remove star" : "Star"}
            data-tooltip={t.starred ? "Remove star" : "Star"}
            onClick={() => void act(t, t.starred ? "unstar" : "star")}
          >
            <Star size={16} />
          </button>
          <button
            className="btn ghost icon"
            aria-label={t.unread ? "Mark as read" : "Mark as unread"}
            data-tooltip={t.unread ? "Mark as read" : "Mark as unread"}
            onClick={() => void act(t, t.unread ? "mark_read" : "mark_unread")}
          >
            {t.unread ? <MailOpen size={16} /> : <Mail size={16} />}
          </button>
          {inInbox && (
            <button
              className="btn ghost icon"
              aria-label="Archive"
              data-tooltip="Archive"
              onClick={() => void act(t, "archive")}
            >
              <Archive size={16} />
            </button>
          )}
          {!inBin && (
            <button
              className="btn ghost icon"
              aria-label="Move to bin"
              data-tooltip="Move to bin"
              onClick={() => void act(t, "trash")}
            >
              <Trash2 size={16} />
            </button>
          )}
        </div>
      )}
    </li>
  );
}
