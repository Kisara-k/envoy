import { useEffect, useMemo, useRef, useState } from "react";
import {
  Archive,
  ArrowLeft,
  CircleAlert,
  ImageOff,
  Inbox,
  Mail,
  MailOpen,
  Paperclip,
  Star,
  Trash2,
} from "lucide-react";
import { api } from "../core/api";
import { fileSize, fullDate, linkify, shortDate } from "../core/format";
import { keyOf } from "../core/listing";
import { useMail } from "../core/store";
import type { Message, ThreadSummary } from "../core/types";
import { toneOf } from "../design/tones";
import { act } from "./act";
import { Notice } from "../theme-kit/ui/Notice";

export function Reader() {
  const s = useMail();
  const listed = s.threads.find((t) => keyOf(t) === s.openKey);

  // The conversation as the actions need it: the list row when it is listed, else built from what is open.
  const thread: ThreadSummary | null = useMemo(() => {
    if (listed) return listed;
    if (!s.detail) return null;
    const labels = [...new Set(s.detail.messages.flatMap((m) => m.labels))];
    return {
      accountId: s.detail.accountId,
      id: s.detail.id,
      historyId: s.detail.historyId,
      subject: s.detail.subject,
      senders: [],
      snippet: "",
      dateMs: 0,
      messageCount: s.detail.messages.length,
      unread: labels.includes("UNREAD"),
      starred: labels.includes("STARRED"),
      labels,
    };
  }, [listed, s.detail]);

  if (!s.openKey) {
    return (
      <section className="pane card flush reader" aria-label="Conversation">
        <div className="empty">
          <Mail />
          <h2 className="empty-title">No conversation open</h2>
          <p>Choose one from the list to read it here.</p>
        </div>
      </section>
    );
  }

  const blocked = s.detail?.messages.some((m) => m.remoteBlocked) ?? false;
  const inInbox = thread?.labels.includes("INBOX") ?? false;
  const inBin = thread?.labels.includes("TRASH") ?? false;

  return (
    <section className="pane card flush reader" aria-label="Conversation">
      <header className="reader-head">
        <button
          className="btn ghost icon back"
          aria-label="Back to the list"
          data-tooltip="Back to the list (Esc)"
          onClick={s.close}
        >
          <ArrowLeft size={18} />
        </button>
        <div className="reader-title">
          <h2>{s.detail?.subject ?? listed?.subject ?? "Opening"}</h2>
          {thread && (
            <span className="badge tag">
              <span className="dot" style={{ background: toneOf(s.accounts, thread.accountId) }} />
              <span className="truncate">{thread.accountId}</span>
            </span>
          )}
        </div>
        {thread && s.readOnly && (
          <span className="badge" data-tooltip="Envoy only reads your mail. Change this in Settings">
            Read-only
          </span>
        )}
        {thread && !s.readOnly && (
          <div className="reader-tools">
            {inInbox ? (
              <button
                className="btn"
                data-tooltip="Archive (E)"
                aria-label="Archive"
                onClick={() => void act(thread, "archive")}
              >
                <Archive size={16} />
                <span>Archive</span>
              </button>
            ) : (
              !inBin && (
                <button
                  className="btn"
                  data-tooltip="Move back to the inbox"
                  aria-label="Move to inbox"
                  onClick={() => void act(thread, "move_to_inbox")}
                >
                  <Inbox size={16} />
                  <span>Move to inbox</span>
                </button>
              )
            )}
            {inBin ? (
              <button
                className="btn"
                data-tooltip="Take out of the bin"
                aria-label="Restore"
                onClick={() => void act(thread, "move_to_inbox")}
              >
                <Inbox size={16} />
                <span>Restore</span>
              </button>
            ) : (
              <button
                className="btn ghost danger"
                data-tooltip="Move to bin (Delete)"
                aria-label="Move to bin"
                onClick={() => void act(thread, "trash")}
              >
                <Trash2 size={16} />
                <span>Bin</span>
              </button>
            )}
            <span className="sep" />
            <button
              className="btn ghost icon"
              aria-label={thread.unread ? "Mark as read" : "Mark as unread"}
              data-tooltip={thread.unread ? "Mark as read (U)" : "Mark as unread (U)"}
              onClick={() => void act(thread, thread.unread ? "mark_read" : "mark_unread")}
            >
              {thread.unread ? <MailOpen size={17} /> : <Mail size={17} />}
            </button>
            <button
              className="btn ghost icon"
              aria-pressed={thread.starred}
              aria-label={thread.starred ? "Remove star" : "Star"}
              data-tooltip={thread.starred ? "Remove star (S)" : "Star (S)"}
              onClick={() => void act(thread, thread.starred ? "unstar" : "star")}
            >
              <Star size={17} />
            </button>
          </div>
        )}
      </header>

      {blocked && (
        <Notice
          icon={<ImageOff />}
          action={
            <button className="btn" onClick={() => void s.showImages()}>
              Show images
            </button>
          }
        >
          Images are hidden so the sender cannot tell that you opened this.
        </Notice>
      )}

      {s.detailError ? (
        <div className="empty">
          <CircleAlert />
          <h2 className="empty-title">This conversation could not be opened</h2>
          <p>{s.detailError}</p>
          {listed && (
            <button className="btn" onClick={() => void s.open(listed)}>
              Try again
            </button>
          )}
        </div>
      ) : !s.detail ? (
        <div className="messages" aria-busy="true">
          <div className="message skeleton">
            <i />
            <i />
          </div>
        </div>
      ) : (
        <Messages key={s.openKey} messages={s.detail.messages} showRemote={s.showRemote} />
      )}
    </section>
  );
}

function Messages({ messages, showRemote }: { messages: Message[]; showRemote: boolean }) {
  // Older messages that were already read start folded to their first line.
  const [open, setOpen] = useState(
    () => new Set(messages.filter((m, i) => i === messages.length - 1 || m.unread).map((m) => m.id)),
  );
  const toggle = (id: string) =>
    setOpen((was) => {
      const next = new Set(was);
      if (!next.delete(id)) next.add(id);
      return next;
    });

  return (
    <ol className="messages">
      {messages.map((m) => {
        const expanded = open.has(m.id) || messages.length === 1;
        const name = m.from.name || m.from.email;
        return (
          <li className="message" key={m.id}>
            <button className="message-head" aria-expanded={expanded} onClick={() => toggle(m.id)}>
              <span className="who">
                <strong className="truncate">{name}</strong>
                {m.from.name && expanded && <span className="truncate">{m.from.email}</span>}
                {!expanded && <span className="truncate">{m.snippet}</span>}
              </span>
              <span className="when" data-tooltip={fullDate(m.dateMs)}>
                {shortDate(m.dateMs)}
              </span>
              {expanded && (
                <span className="to-line truncate">
                  To {[...m.to, ...m.cc].map((a) => a.name || a.email).join(", ") || "undisclosed recipients"}
                </span>
              )}
            </button>
            {expanded && (
              <div className="message-body">
                {m.bodyHtml !== null ? (
                  <HtmlBody html={m.bodyHtml} showRemote={showRemote} title={`Message from ${name}`} />
                ) : (
                  <TextBody text={m.bodyText ?? ""} />
                )}
                {m.attachments.length > 0 && (
                  <ul className="attachments" aria-label="Attachments">
                    {m.attachments.map((a, i) => (
                      <li className="file" key={i} data-tooltip={a.filename}>
                        <Paperclip className="icon" size={14} />
                        <span className="truncate">{a.filename}</span>
                        <small>{fileSize(a.size)}</small>
                      </li>
                    ))}
                  </ul>
                )}
              </div>
            )}
          </li>
        );
      })}
    </ol>
  );
}

function TextBody({ text }: { text: string }) {
  if (!text.trim()) return <pre>This message has no text.</pre>;
  return (
    <pre>
      {linkify(text).map((part, i) =>
        part.href ? (
          <button key={i} className="link" onClick={() => void api.openLink(part.href!)}>
            {part.text}
          </button>
        ) : (
          part.text
        ),
      )}
    </pre>
  );
}

/**
 * Shows a message's HTML in a frame that cannot run scripts. The frame carries its own content
 * policy (nothing loads except images, and those only when asked for), and links are handed to the
 * shell, which opens web and mail links in the system browser.
 */
function HtmlBody({ html, showRemote, title }: { html: string; showRemote: boolean; title: string }) {
  const frame = useRef<HTMLIFrameElement>(null);
  const [height, setHeight] = useState(120);
  const doc = useMemo(() => {
    const images = showRemote ? "https: http: data:" : "data:";
    return `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src ${images}; style-src 'unsafe-inline'">
<style>html{color-scheme:light}body{margin:0;padding:16px;font:14px/1.5 'Segoe UI',system-ui,sans-serif;color:#1f2321;background:#fff;overflow-wrap:anywhere}img{max-width:100%;height:auto}table{max-width:100%}a{color:#0b6b4f}</style>
</head><body>${html}</body></html>`;
  }, [html, showRemote]);

  useEffect(() => {
    const el = frame.current;
    if (!el) return;
    let observer: ResizeObserver | undefined;
    const wire = () => {
      const inner = el.contentDocument;
      if (!inner?.body) return;
      const fit = () => setHeight(Math.ceil(inner.documentElement.scrollHeight));
      fit();
      observer?.disconnect();
      observer = new ResizeObserver(fit);
      observer.observe(inner.body);
      const follow = (e: MouseEvent) => {
        const link = (e.target as Element | null)?.closest?.("a[href]");
        if (!link) return;
        e.preventDefault();
        void api.openLink((link as HTMLAnchorElement).href).catch(() => undefined);
      };
      inner.addEventListener("click", follow);
      inner.addEventListener("auxclick", follow);
    };
    el.addEventListener("load", wire);
    wire();
    return () => {
      el.removeEventListener("load", wire);
      observer?.disconnect();
    };
  }, [doc]);

  return (
    <iframe ref={frame} aria-label={title} sandbox="allow-same-origin" srcDoc={doc} style={{ height }} />
  );
}
