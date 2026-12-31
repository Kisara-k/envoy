import { useEffect, useRef, useState } from "react";
import {
  ChevronDown,
  CircleAlert,
  ExternalLink,
  Flag,
  Inbox as InboxIcon,
  RefreshCw,
  Send,
} from "lucide-react";
import { api } from "../../core/api";
import { say, useDigest, useList } from "../../core/digest";
import { useMail } from "../../core/store";
import { ago } from "../../core/digest-format";
import type { ChatMessage, Item, LinkStatus, Source } from "../../core/digest-types";
import { shortDate } from "../../core/format";
import { undoWith } from "../../core/undo";
import { useUnsaved } from "../../core/unsaved";
import { toast } from "../../theme-kit/ui/toast";
import { ToggleBar } from "../../theme-kit/ui/ToggleBar";
import { FilterLine, LoadError, NothingMatches } from "./Opportunities";
import { open } from "./Story";

type Show = "important" | "all";
const SHOWS: { value: Show; label: string }[] = [
  { value: "important", label: "Important" },
  { value: "all", label: "Everything" },
];

/** The pairing code, drawn from rows of 1 and 0 with the quiet border scanners expect. */
function Code({ rows }: { rows: string[] }) {
  const size = rows.length + 8;
  const path = rows
    .flatMap((row, y) => [...row].map((cell, x) => (cell === "1" ? `M${x + 4} ${y + 4}h1v1h-1z` : "")))
    .join("");
  return (
    <svg
      className="pair-code"
      viewBox={`0 0 ${size} ${size}`}
      role="img"
      aria-label="Code to scan with WhatsApp"
    >
      <rect width={size} height={size} fill="#fff" />
      <path d={path} fill="#000" shapeRendering="crispEdges" />
    </svg>
  );
}

/** Linking the owner's WhatsApp account: what it means first, then the code to scan. */
function LinkCard({ link, onChange }: { link: LinkStatus; onChange: (next: LinkStatus) => void }) {
  const [agreed, setAgreed] = useState(false);
  const [busy, setBusy] = useState(false);
  const start = async () => {
    setBusy(true);
    try {
      onChange(await api.whatsappLink());
    } catch (error) {
      say(error);
    }
    setBusy(false);
  };
  if (link.state === "unavailable") return null;
  if (link.state === "pairing" && link.code) {
    return (
      <section className="link-card">
        <Code rows={link.code} />
        <div>
          <h3>Scan with your phone</h3>
          <ol className="steps">
            <li>Open WhatsApp on your phone.</li>
            <li>Go to Settings, then Linked devices.</li>
            <li>Choose Link a device and point the phone at this code.</li>
          </ol>
          <p className="secondary">
            The code changes every few seconds. This card closes once the phone has linked.
          </p>
        </div>
      </section>
    );
  }
  return (
    <section className="link-card text">
      <div>
        <h3>Link your WhatsApp account</h3>
        <p className="secondary">
          Envoy joins your account as a linked device, like WhatsApp Web, and keeps the text of messages that
          arrive from then on. It does not show you as online, send read receipts, or load older messages.
        </p>
        <div className="notice warn">
          <CircleAlert />
          <p>
            WhatsApp offers no official way to do this for a personal account. Envoy uses an unofficial
            client, which WhatsApp's terms do not allow, and WhatsApp can restrict or ban an account for it.
            Link only if you accept that risk.
          </p>
        </div>
        {link.message && (
          <div className="notice danger" role="alert">
            <CircleAlert />
            <p>{link.message}</p>
          </div>
        )}
        <label className="check">
          <input type="checkbox" checked={agreed} onChange={(e) => setAgreed(e.target.checked)} />
          <span>I understand the risk to my account</span>
        </label>
        <button
          className="btn primary"
          disabled={!agreed || busy || link.state === "starting"}
          onClick={start}
        >
          {busy || link.state === "starting" ? "Connecting to WhatsApp" : "Show the code to scan"}
        </button>
      </div>
    </section>
  );
}

/** What Envoy reads for the Inbox: each mail account and the WhatsApp link, with its switch. */
function Reading({
  sources,
  link,
  change,
  onLink,
  onUnlink,
}: {
  sources: Source[];
  link: LinkStatus | null;
  change: (next: Source) => void;
  onLink: () => void;
  onUnlink: () => void;
}) {
  const show = useDigest((s) => s.show);
  const mail = sources.filter((s) => s.kind === "mail");
  const chat = sources.find((s) => s.kind === "whatsapp");
  const state = (s: Source) =>
    !s.enabled
      ? "Off: nothing is sent to the model"
      : s.lastError
        ? s.lastError
        : s.lastOkMs
          ? `Read ${ago(s.lastOkMs)}`
          : "Not read yet";
  return (
    <ul className="source-list reading">
      {mail.map((s) => (
        <li key={s.id} className="source" data-off={!s.enabled}>
          <input
            type="checkbox"
            role="switch"
            className="switch"
            checked={s.enabled}
            aria-label={`Let Envoy judge mail from ${s.name}`}
            onChange={(e) => change({ ...s, enabled: e.target.checked })}
          />
          <div className="source-name">
            <b className="truncate">{s.name}</b>
            <span className={s.enabled && s.lastError ? "error" : "secondary"}>{state(s)}</span>
          </div>
          <span className="badge tag">
            <span className="truncate">Gmail</span>
          </span>
        </li>
      ))}
      {mail.length === 0 && (
        <li className="source" data-off="true">
          <div className="source-name">
            <b>No Gmail account connected</b>
            <span className="secondary">Connect one to have its mail judged here</span>
          </div>
          <button className="btn ghost" onClick={() => show("mail")}>
            Connect under Mail
          </button>
        </li>
      )}
      {chat && link?.linked ? (
        <li className="source" data-off={!chat.enabled}>
          <input
            type="checkbox"
            role="switch"
            className="switch"
            checked={chat.enabled}
            aria-label="Let Envoy judge WhatsApp chats"
            onChange={(e) => change({ ...chat, enabled: e.target.checked })}
          />
          <div className="source-name">
            <b>WhatsApp</b>
            <span className={link.state === "connected" ? "secondary" : "error"}>
              {link.state === "connected" ? state(chat) : "Reconnecting to WhatsApp"}
            </span>
          </div>
          <label
            className="check inline"
            data-tooltip="Also judge group chats. Off removes what was read from them"
          >
            <input
              type="checkbox"
              checked={chat.config.groups ?? false}
              disabled={!chat.enabled}
              onChange={(e) => change({ ...chat, config: { ...chat.config, groups: e.target.checked } })}
            />
            <span>Groups</span>
          </label>
          <button
            className="btn ghost"
            data-tooltip="Remove this device from your account and delete every stored message"
            onClick={onUnlink}
          >
            Unlink
          </button>
        </li>
      ) : (
        link &&
        link.state !== "unavailable" && (
          <li className="source" data-off="true">
            <div className="source-name">
              <b>WhatsApp</b>
              <span className="secondary">Not linked</span>
            </div>
            <button className="btn ghost" onClick={onLink}>
              Link WhatsApp
            </button>
          </li>
        )
      )}
    </ul>
  );
}

/** The stored messages of one chat, and a box to answer it. */
function Chat({ chat, connected }: { chat: string; connected: boolean }) {
  const [messages, setMessages] = useState<ChatMessage[] | null>(null);
  const [text, setText] = useState("");
  useUnsaved(text.trim() !== "");
  const [sending, setSending] = useState(false);
  const readOnly = useMail((s) => s.readOnly);
  const end = useRef<HTMLLIElement>(null);
  const load = () => api.whatsappMessages(chat).then(setMessages, say);
  useEffect(() => {
    void load();
    const stop = api.onWhatsApp(() => void load());
    return () => void stop.then((off) => off());
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [chat]);
  // Newer browsers return a promise from scrollIntoView, which an effect must not return.
  useEffect(() => {
    void end.current?.scrollIntoView({ block: "nearest" });
  }, [messages?.length]);
  const send = async () => {
    const words = text.trim();
    if (!words || sending) return;
    setSending(true);
    try {
      await api.whatsappSend(chat, words);
      setText("");
      await load();
    } catch (error) {
      say(error);
    }
    setSending(false);
  };
  return (
    <div className="chat">
      {messages === null ? (
        <div className="skeleton" aria-busy="true">
          <i />
        </div>
      ) : (
        <ol className="bubbles" aria-label="Messages">
          {messages.map((message) => (
            <li key={message.id} data-me={message.fromMe}>
              {!message.fromMe && message.senderName && <b>{message.senderName}</b>}
              <span>{message.text}</span>
              <time>{shortDate(message.tsMs)}</time>
            </li>
          ))}
          <li ref={end} className="end" aria-hidden="true" />
        </ol>
      )}
      {readOnly ? (
        <p className="hint">
          Read-only mode is on, so you cannot reply from Envoy. Turn it off in Settings to reply.
        </p>
      ) : (
        <>
          <form
            className="reply"
            onSubmit={(e) => {
              e.preventDefault();
              void send();
            }}
          >
            <textarea
              className="input"
              value={text}
              rows={1}
              disabled={!connected}
              aria-label="Reply"
              placeholder={connected ? "Write a reply" : "WhatsApp is reconnecting"}
              onChange={(e) => setText(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault();
                  void send();
                }
              }}
            />
            <button className="btn primary" disabled={!connected || sending || !text.trim()}>
              <Send size={15} />
              {sending ? "Sending" : "Send"}
            </button>
          </form>
          <p className="hint">
            Sent from your WhatsApp account exactly as typed. Envoy never sends on its own.
          </p>
        </>
      )}
    </div>
  );
}

function Row({
  item,
  open: isOpen,
  connected,
  toggle,
  setImportant,
}: {
  item: Item;
  open: boolean;
  connected: boolean;
  toggle: () => void;
  setImportant: (important: boolean | null) => void;
}) {
  const chat = item.sourceKind === "whatsapp";
  const who = chat ? "WhatsApp" : item.author.split("<")[0].trim() || item.sourceName;
  return (
    <li className="story msg" data-aside={!item.important} data-open={isOpen}>
      <div className="msg-row">
        <button className="msg-main" aria-expanded={isOpen} onClick={toggle}>
          <span className="msg-title">
            <b className="truncate">{item.title || "(no subject)"}</b>
            <span className="secondary when">{ago(item.publishedMs ?? item.foundMs)}</span>
          </span>
          <span className="blurb">{item.summary || item.excerpt}</span>
          <span className="entry-foot">
            <span className="badge tag">
              <span className="truncate">{who}</span>
            </span>
            {item.lane === null ? (
              <span className="secondary">Not judged yet</span>
            ) : item.important ? (
              <span className="lane" data-lane="mail">
                Important
              </span>
            ) : (
              <span className="secondary">Not important</span>
            )}
            {item.why && <span className="secondary reason truncate">{item.why}</span>}
          </span>
        </button>
        <button
          className="btn ghost icon flag"
          aria-pressed={item.important}
          aria-label={item.important ? `Mark ${item.title} not important` : `Mark ${item.title} important`}
          data-tooltip={item.important ? "Mark not important" : "Mark important"}
          onClick={() => setImportant(!item.important)}
        >
          <Flag size={15} />
        </button>
        <ChevronDown className="chev" size={15} aria-hidden="true" />
      </div>
      {isOpen && (
        <div className="msg-body">
          {item.importantSet !== null && (
            <p className="hint">
              You marked this {item.importantSet ? "important" : "not important"}. Envoy uses that as an
              example.{" "}
              <button className="link" onClick={() => setImportant(null)}>
                Use Envoy's verdict
              </button>
            </p>
          )}
          {chat && item.chat ? (
            <Chat chat={item.chat} connected={connected} />
          ) : (
            <>
              <p className="from secondary">{item.author}</p>
              <p className="excerpt">{item.excerpt}</p>
              <div className="msg-actions">
                <button className="btn ghost" onClick={() => open(item.url)}>
                  <ExternalLink size={15} />
                  Open in Gmail
                </button>
              </div>
            </>
          )}
        </div>
      )}
    </li>
  );
}

export function Inbox() {
  const version = useDigest((s) => s.version);
  const running = useDigest((s) => s.run.running);
  const start = useDigest((s) => s.start);
  const [show, setShow] = useState<Show>("important");
  const list = useList("inbox", { importantOnly: show === "important", limit: 100 });
  const items = list.result?.items ?? null;
  const [sources, setSources] = useState<Source[]>([]);
  const [link, setLink] = useState<LinkStatus | null>(null);
  const [linking, setLinking] = useState(false);
  const [openId, setOpenId] = useState<number | null>(null);

  const loadSources = () =>
    api
      .listSources()
      .then((all) => setSources(all.filter((s) => s.kind === "mail" || s.kind === "whatsapp")), say);
  useEffect(() => {
    const look = () => {
      api.whatsappStatus().then(setLink, say);
      void loadSources();
    };
    look();
    const stop = api.onWhatsApp(look);
    return () => void stop.then((off) => off());
  }, [version]);
  useEffect(() => {
    if (link?.state === "connected") setLinking(false);
  }, [link?.state]);

  const change = async (next: Source) => {
    try {
      await api.saveSource(next);
    } catch (error) {
      say(error);
    }
  };
  const unlink = async () => {
    try {
      setLink(await api.whatsappUnlink());
    } catch (error) {
      say(error);
    }
  };
  const setImportant = async (item: Item, important: boolean | null) => {
    const was = item.importantSet;
    try {
      await api.setImportant(item.id, important);
      // Under Important, one marked otherwise leaves the list.
      if (show === "important" && important === false)
        toast("Marked not important", "success", {
          undo: undoWith(() => api.setImportant(item.id, was)),
        });
    } catch (error) {
      say(error);
    }
  };

  const on = sources.filter((s) => s.enabled).length;
  const pairing =
    link !== null && !link.linked && (linking || link.state === "pairing" || link.state === "starting");
  return (
    <div className="page">
      <div className="page-grid">
        <main className="pane card flush brief">
          <header className="page-head">
            <div>
              <h2>Inbox</h2>
              <p className="secondary">
                Mail and WhatsApp chats, each with Envoy's verdict on whether it needs you. Flag a row to
                overrule it.
              </p>
            </div>
            <div className="head-actions">
              <button
                className="btn ghost"
                disabled={running || on === 0}
                onClick={() => void start("collect")}
              >
                <RefreshCw size={15} />
                Check now
              </button>
            </div>
          </header>

          <section className="brief-section">
            <h3>Reading from</h3>
            <Reading
              sources={sources}
              link={link}
              change={(next) => void change(next)}
              onLink={() => setLinking(true)}
              onUnlink={() => void unlink()}
            />
            {pairing && link && <LinkCard link={link} onChange={setLink} />}
          </section>

          <div>
            <ToggleBar aria-label="Which messages" value={show} options={SHOWS} onChange={setShow} />
          </div>

          <FilterLine list={list} />
          {list.failed ? (
            <LoadError message={list.failed} retry={list.retry} />
          ) : items === null ? (
            <div className="skeleton" aria-busy="true">
              <i />
              <i />
            </div>
          ) : items.length === 0 && on > 0 && list.filter ? (
            <NothingMatches clear={list.clear} />
          ) : items.length === 0 ? (
            <div className="empty">
              <InboxIcon />
              <h2 className="empty-title">
                {on === 0
                  ? "Nothing is switched on"
                  : show === "important"
                    ? "Nothing needs you"
                    : "No messages yet"}
              </h2>
              <p>
                {on === 0
                  ? "Switch a mail account or WhatsApp on above. Until then nothing from them is sent to the model."
                  : show === "important"
                    ? "Envoy found nothing important in what it has read. Everything shows the rest."
                    : "Messages appear here after Envoy has read and judged them."}
              </p>
            </div>
          ) : (
            <ol className="stories">
              {items.map((item) => (
                <Row
                  key={item.id}
                  item={item}
                  open={openId === item.id}
                  connected={link?.state === "connected"}
                  toggle={() => setOpenId(openId === item.id ? null : item.id)}
                  setImportant={(important) => void setImportant(item, important)}
                />
              ))}
            </ol>
          )}
        </main>
      </div>
    </div>
  );
}
