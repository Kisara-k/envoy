import { useEffect, useState } from "react";
import { CircleAlert, Plus, Rss, Trash2 } from "lucide-react";
import { api } from "../../core/api";
import { say, useDigest } from "../../core/digest";
import { ago, every } from "../../core/digest-format";
import {
  NOISY_SHARE,
  type Source,
  type SourceKind,
  type SourceNoise,
  type Trial,
} from "../../core/digest-types";
import { messageOf } from "../../core/types";
import { undoOf } from "../../core/undo";
import { useUnsaved } from "../../core/unsaved";
import { Select } from "../../theme-kit/ui/Combobox";
import { toast } from "../../theme-kit/ui/toast";
import { LoadError } from "./Opportunities";

const KINDS: Record<SourceKind, { name: string; ask: string; hint: string; needs?: "x" | "reddit" }> = {
  feed: { name: "Feed", ask: "Feed address", hint: "https://example.org/feed.xml" },
  hacker_news: {
    name: "Hacker News",
    ask: "Search words (optional)",
    hint: "Leave empty for the front page",
  },
  reddit: { name: "Reddit", ask: "Community", hint: "LocalLLaMA", needs: "reddit" },
  x: { name: "X", ask: "Account or list", hint: "@name or list:1234567890", needs: "x" },
  devpost: { name: "Devpost", ask: "Search words (optional)", hint: "Leave empty for all open hackathons" },
  page: { name: "Web page", ask: "Page address", hint: "https://example.org/events" },
  mail: { name: "Mail", ask: "", hint: "" },
  whatsapp: { name: "WhatsApp", ask: "", hint: "" },
};
const ADDABLE: SourceKind[] = ["feed", "page", "hacker_news", "devpost", "reddit", "x"];
const EVERY = [60, 180, 360, 720, 1440];

const blank = (kind: SourceKind): Source => ({
  id: 0,
  kind,
  name: "",
  config: { target: "" },
  laneHint: kind === "devpost" ? "opportunity" : null,
  enabled: true,
  everyMin: kind === "x" ? 360 : 180,
  lastRunMs: null,
  lastOkMs: null,
  lastError: null,
  itemCount: 0,
});

function Noise({ noise }: { noise: SourceNoise }) {
  const noisy = noise.share >= NOISY_SHARE;
  return (
    <span className={noisy ? "noise" : "secondary"}>
      {noisy ? "Noisy: " : ""}
      {Math.round(noise.share * 100)}% not worth showing ({noise.notWorth} of {noise.judged} judged in four
      weeks)
    </span>
  );
}

function Row({
  source,
  noise,
  change,
  remove,
}: {
  source: Source;
  noise?: SourceNoise;
  change: (s: Source) => void;
  remove?: () => void;
}) {
  const state = !source.enabled
    ? "Off"
    : source.lastError
      ? source.lastError
      : source.lastOkMs
        ? `Read ${ago(source.lastOkMs)}`
        : "Not read yet";
  return (
    <li className="source" data-off={!source.enabled}>
      <input
        type="checkbox"
        role="switch"
        className="switch"
        checked={source.enabled}
        aria-label={`Collect from ${source.name}`}
        onChange={(e) => change({ ...source, enabled: e.target.checked })}
      />
      <div className="source-name">
        <b className="truncate">{source.name}</b>
        <span className={source.enabled && source.lastError ? "error" : "secondary"}>
          {source.enabled && source.lastError && <CircleAlert className="icon" size={13} />}
          {state}
        </span>
        {noise && <Noise noise={noise} />}
      </div>
      <span className="badge tag">
        <span className="truncate">{KINDS[source.kind].name}</span>
      </span>
      <Select
        className="how-often"
        aria-label={`How often to read ${source.name}`}
        value={String(source.everyMin)}
        onChange={(minutes) => change({ ...source, everyMin: Number(minutes) })}
        options={[...new Set([...EVERY, source.everyMin])]
          .sort((a, b) => a - b)
          .map((m) => ({ value: String(m), label: every(m) }))}
      />
      <span className="secondary stories-count">{source.itemCount} stories</span>
      {remove ? (
        <button
          className="btn ghost icon"
          aria-label={`Remove ${source.name}`}
          data-tooltip="Remove this source and its stories"
          onClick={remove}
        >
          <Trash2 size={15} />
        </button>
      ) : (
        <span className="icon-gap" />
      )}
    </li>
  );
}

export function Sources() {
  const reload = useDigest((s) => s.reload);
  const keys = useDigest((s) => s.overview?.keys);
  const show = useDigest((s) => s.show);
  const [sources, setSources] = useState<Source[] | null>(null);
  const [starters, setStarters] = useState<Source[]>([]);
  const [noise, setNoise] = useState<SourceNoise[]>([]);
  const [failed, setFailed] = useState<string | null>(null);
  const version = useDigest((s) => s.version);
  const [draft, setDraft] = useState<Source>(blank("feed"));
  useUnsaved(JSON.stringify(draft) !== JSON.stringify(blank(draft.kind)));
  const [trial, setTrial] = useState<Trial | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<"try" | "add" | null>(null);

  const load = () =>
    Promise.all([api.listSources(), api.starterSources(), api.sourceNoise()]).then(
      ([all, suggested, shares]) => {
        setSources(all);
        setStarters(suggested);
        setNoise(shares);
        setFailed(null);
      },
      (e) => setFailed(messageOf(e)),
    );
  useEffect(() => void load(), [version]);

  const change = async (source: Source) => {
    setSources((all) => all?.map((s) => (s.id === source.id ? source : s)) ?? null);
    try {
      await api.saveSource(source);
    } catch (e) {
      say(e);
    }
    await load();
    void reload();
  };
  const remove = async (source: Source) => {
    try {
      await api.deleteSource(source.id);
      toast(`${source.name} removed`, "success", { undo: await undoOf("source", source.id) });
    } catch (e) {
      say(e);
    }
    await load();
    void reload();
  };
  const addStarters = async () => {
    try {
      for (const s of starters) await api.saveSource(s);
    } catch (e) {
      say(e);
    }
    await load();
    void reload();
  };
  const tryIt = async () => {
    setBusy("try");
    setError(null);
    setTrial(null);
    try {
      setTrial(await api.trySource(draft));
    } catch (e) {
      setError(messageOf(e));
    }
    setBusy(null);
  };
  const add = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy("add");
    setError(null);
    try {
      await api.saveSource(draft);
      setDraft(blank(draft.kind));
      setTrial(null);
      await load();
      void reload();
    } catch (err) {
      setError(messageOf(err));
    }
    setBusy(null);
  };

  const kind = KINDS[draft.kind];
  const missingKey = kind.needs && keys && !keys[kind.needs];
  const publicSources = sources?.filter((s) => s.kind !== "mail" && s.kind !== "whatsapp") ?? [];
  const mail = sources?.filter((s) => s.kind === "mail" || s.kind === "whatsapp") ?? [];

  return (
    <div className="page">
      <div className="page-grid">
        <main className="pane card flush brief">
          <header className="page-head">
            <div>
              <h2>Sources</h2>
              <p className="secondary">
                Where Envoy looks. Each source is read on its own schedule and fails on its own.
              </p>
            </div>
          </header>

          {starters.length > 0 && (
            <section className="setup-card">
              <h3>Suggested sources</h3>
              <p className="secondary">{starters.map((s) => s.name).join(", ")}.</p>
              <div className="form-row">
                <button
                  className={publicSources.length === 0 ? "btn primary" : "btn"}
                  onClick={() => void addStarters()}
                >
                  <Plus size={15} />
                  Add all {starters.length}
                </button>
              </div>
            </section>
          )}

          {failed ? (
            <LoadError message={failed} retry={() => void load()} />
          ) : sources === null ? (
            <div className="skeleton" aria-busy="true">
              <i />
              <i />
            </div>
          ) : publicSources.length === 0 ? (
            <div className="empty">
              <Rss />
              <h2 className="empty-title">No sources yet</h2>
              <p>Add the suggested ones above, or your own below.</p>
            </div>
          ) : (
            <ul className="source-list">
              {publicSources.map((s) => (
                <Row
                  key={s.id}
                  source={s}
                  noise={noise.find((n) => n.sourceId === s.id)}
                  change={(next) => void change(next)}
                  remove={() => void remove(s)}
                />
              ))}
            </ul>
          )}

          <section className="brief-section">
            <h3>Add a source</h3>
            <form className="add-source" onSubmit={(e) => void add(e)}>
              <label className="field kind">
                Kind
                <Select
                  aria-label="Kind"
                  value={draft.kind}
                  onChange={(kind) => {
                    setDraft(blank(kind as SourceKind));
                    setTrial(null);
                    setError(null);
                  }}
                  options={ADDABLE.map((k) => ({ value: k, label: KINDS[k].name }))}
                />
              </label>
              <label className="field target">
                {kind.ask}
                <input
                  className="input"
                  value={
                    draft.kind === "hacker_news" || draft.kind === "devpost"
                      ? (draft.config.query ?? "")
                      : draft.config.target
                  }
                  placeholder={kind.hint}
                  onChange={(e) =>
                    setDraft(
                      draft.kind === "hacker_news" || draft.kind === "devpost"
                        ? { ...draft, config: { ...draft.config, query: e.target.value } }
                        : { ...draft, config: { ...draft.config, target: e.target.value } },
                    )
                  }
                />
              </label>
              <label className="field name">
                Name (optional)
                <input
                  className="input"
                  value={draft.name}
                  onChange={(e) => setDraft({ ...draft, name: e.target.value })}
                />
              </label>
              <label className="check">
                <input
                  type="checkbox"
                  checked={draft.laneHint === "opportunity"}
                  onChange={(e) => setDraft({ ...draft, laneHint: e.target.checked ? "opportunity" : null })}
                />
                Lists opportunities
              </label>
              <div className="form-row">
                <button type="button" className="btn" disabled={busy !== null} onClick={() => void tryIt()}>
                  {busy === "try" ? "Trying" : "Try it"}
                </button>
                <button type="submit" className="btn primary" disabled={busy !== null}>
                  <Plus size={15} />
                  Add source
                </button>
              </div>
            </form>
            {draft.kind === "page" && (
              <p className="secondary note">
                Envoy remembers the page and tells you when new text appears on it. The first read only
                records it.
              </p>
            )}
            {missingKey && (
              <p className="secondary note">
                {kind.name} needs your own API key.{" "}
                <button className="link" onClick={() => show("settings")}>
                  Add it in Settings
                </button>
              </p>
            )}
            {draft.kind === "x" && (
              <p className="secondary note">
                X charges for every post read. Envoy stays inside the daily limit set in Settings.
              </p>
            )}
            {error && (
              <div className="notice danger" role="alert">
                <CircleAlert />
                <p>{error}</p>
              </div>
            )}
            {trial && (
              <div className="trial">
                <b>
                  {trial.count === 0
                    ? "It answered, with nothing new right now"
                    : `It would bring ${trial.count} stories, such as:`}
                </b>
                <ul>
                  {trial.titles.map((t) => (
                    <li key={t} className="truncate">
                      {t}
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </section>

          <section className="brief-section">
            <h3>Mail and WhatsApp</h3>
            <p className="secondary note">
              Switch an account on to let Envoy send its recent messages to the model, show what needs you in
              the Inbox and bring it into the brief. Off means its messages never leave this computer. Links
              inside messages are never opened.{" "}
              <button className="link" onClick={() => show("inbox")}>
                WhatsApp is linked under Inbox
              </button>
            </p>
            {mail.length === 0 ? (
              <p className="secondary note">
                No account is connected.{" "}
                <button className="link" onClick={() => show("mail")}>
                  Connect one under Mail
                </button>
              </p>
            ) : (
              <ul className="source-list">
                {mail.map((s) => (
                  <Row
                    key={s.id}
                    source={s}
                    noise={noise.find((n) => n.sourceId === s.id)}
                    change={(next) => void change(next)}
                  />
                ))}
              </ul>
            )}
          </section>
        </main>
      </div>
    </div>
  );
}
