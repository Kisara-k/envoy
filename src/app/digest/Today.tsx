import { useEffect, useState } from "react";
import { Check, CircleAlert, CircleCheck, Copy, LoaderCircle, Newspaper, RefreshCw } from "lucide-react";
import { api } from "../../core/api";
import { say, useDigest } from "../../core/digest";
import { ago, longDay, shortDay } from "../../core/digest-format";
import type { Brief, BriefRef, Entry } from "../../core/digest-types";
import { BriefUsage, openModels } from "./Models";
import { Deadline, Facts, Marks, StoryTitle, open } from "./Story";

function EntryCard({ entry, kind }: { entry: Entry; kind: "knowledge" | "opportunity" | "mail" }) {
  const item = entry.item;
  const show = useDigest((s) => s.show);
  return (
    <li className="entry">
      <div className="entry-head">
        <StoryTitle title={entry.title} url={entry.url} />
        {item && <Marks item={item} />}
      </div>
      <p className="blurb">{entry.blurb}</p>
      {entry.why && (
        <p className="why">
          <b>Why</b>
          {entry.why}
        </p>
      )}
      {kind === "opportunity" && item?.opportunity && <Facts opportunity={item.opportunity} />}
      <div className="entry-foot">
        <span className="badge tag">
          <span className="truncate">{kind === "mail" && item?.author ? item.author : entry.sourceName}</span>
        </span>
        {item?.signals && <span className="secondary">{item.signals}</span>}
        {item && item.coverage > 0 && (
          <span className="secondary">
            Also in {item.coverage} other {item.coverage === 1 ? "source" : "sources"}
          </span>
        )}
        {entry.action && (
          <button className="btn next" onClick={() => (item?.chat ? show("inbox") : open(entry.url))}>
            {entry.action}
          </button>
        )}
      </div>
    </li>
  );
}

function Section({
  title,
  entries,
  kind,
}: {
  title: string;
  entries: Entry[];
  kind: "knowledge" | "opportunity" | "mail";
}) {
  if (entries.length === 0) return null;
  return (
    <section className="brief-section">
      <h3>
        {title}
        <span className="badge">{entries.length}</span>
      </h3>
      <ol className="entries">
        {entries.map((e) => (
          <EntryCard key={e.itemId} entry={e} kind={kind} />
        ))}
      </ol>
    </section>
  );
}

function Setup() {
  const overview = useDigest((s) => s.overview)!;
  const show = useDigest((s) => s.show);
  const steps: [boolean, string, string, () => void, string][] = [
    [
      overview.modelReady,
      "Choose a model",
      overview.modelProblem ?? "Each task runs on one of your presets: Claude, OpenRouter or Ollama.",
      openModels,
      "Open Models",
    ],
    [
      overview.profileSet,
      "Describe what you care about",
      "A few lines on your interests decide what reaches you.",
      () => show("settings"),
      "Write profile",
    ],
    [
      overview.sourcesEnabled > 0,
      "Choose your sources",
      "Start from the suggested list, then add your own.",
      () => show("sources"),
      "Open Sources",
    ],
  ];
  if (steps.every(([done]) => done)) return null;
  return (
    <section className="setup-card">
      <h3>Finish setting up</h3>
      <ul>
        {steps.map(([done, title, text, go, label]) => (
          <li key={title} data-done={done}>
            {done ? <CircleCheck className="icon" size={18} /> : <span className="todo-ring" />}
            <div>
              <b>{title}</b>
              <p>{text}</p>
            </div>
            {!done && (
              <button className="btn" onClick={go}>
                {label}
              </button>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}

export function Today() {
  const overview = useDigest((s) => s.overview);
  const run = useDigest((s) => s.run);
  const start = useDigest((s) => s.start);
  const show = useDigest((s) => s.show);
  const [briefs, setBriefs] = useState<BriefRef[]>([]);
  const [older, setOlder] = useState<Brief | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    api.listBriefs().then(setBriefs, say);
    setOlder(null);
  }, [overview?.brief?.id, overview?.brief?.createdMs]);

  if (!overview) return <div className="page" aria-busy="true" />;

  const brief = older ?? overview.brief;
  const showingToday = !older && overview.isToday;
  const ready = overview.modelReady && overview.sourcesEnabled > 0;
  const total = brief ? brief.knowledge.length + brief.opportunities.length + brief.mail.length : 0;
  const last = run.last;

  const copy = async () => {
    if (!brief) return;
    try {
      await navigator.clipboard.writeText(await api.briefMarkdown(brief.id));
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    } catch (error) {
      say(error);
    }
  };

  return (
    <div className="page">
      <div className="page-grid with-aside">
        <main className="pane card flush brief">
          <header className="page-head">
            <div>
              <h2>{brief ? longDay(brief.day) : "Today"}</h2>
              {brief && !showingToday && (
                <p className="secondary">
                  {older ? "An earlier brief." : "The latest brief. Today's has not been written yet."}{" "}
                  {older && (
                    <button className="link" onClick={() => setOlder(null)}>
                      Back to the latest
                    </button>
                  )}
                </p>
              )}
            </div>
            <div className="head-actions">
              {brief && (
                <button
                  className="btn ghost icon"
                  aria-label="Copy as Markdown"
                  data-tooltip="Copy as Markdown"
                  onClick={() => void copy()}
                >
                  {copied ? <Check size={16} /> : <Copy size={16} />}
                </button>
              )}
              <button
                className={overview.isToday ? "btn" : "btn primary"}
                disabled={run.running || !ready}
                data-tooltip={
                  ready ? "Collect from every source and write the brief again" : "Finish setting up first"
                }
                onClick={() => void start("brief")}
              >
                <RefreshCw size={15} className={run.running ? "spin" : undefined} />
                {overview.isToday ? "Rebuild" : "Write today's brief"}
              </button>
            </div>
          </header>

          <Setup />

          {brief ? (
            <>
              <p className="headline">{brief.headline}</p>
              <Section title="Worth knowing" entries={brief.knowledge} kind="knowledge" />
              <Section title="Opportunities" entries={brief.opportunities} kind="opportunity" />
              <Section title="Messages that need you" entries={brief.mail} kind="mail" />
              {total === 0 && (
                <p className="secondary quiet-day">
                  Envoy leaves a brief empty when nothing scored well enough. Everything it collected is in
                  the Library.
                </p>
              )}
            </>
          ) : (
            <div className="empty">
              <Newspaper />
              <h2 className="empty-title">No brief yet</h2>
              <p>
                Envoy reads your sources, keeps what matters to you and writes one short brief a day, at the
                time set in Settings. You can also write the first one now.
              </p>
            </div>
          )}
        </main>

        <aside className="side">
          {overview.deadlines.length > 0 && (
            <section className="pane card flush side-card">
              <h3>Deadlines this week</h3>
              <ul className="side-list">
                {overview.deadlines.map((item) => (
                  <li key={item.id}>
                    <button className="side-row" onClick={() => show("opportunities")}>
                      <span className="side-title">{item.title}</span>
                      {item.opportunity && <Deadline opportunity={item.opportunity} />}
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          )}

          <section className="pane card flush side-card">
            <h3>Collection</h3>
            {run.running ? (
              <p className="running with-mark">
                <LoaderCircle className="spin" size={14} aria-hidden />
                <span>{run.detail || "Working"}</span>
              </p>
            ) : (
              <dl className="stats">
                <dt>Last collected</dt>
                <dd>{overview.lastCollectMs ? ago(overview.lastCollectMs) : "Never"}</dd>
                {last && (
                  <>
                    <dt>Last run</dt>
                    <dd>
                      {last.newItems} new, {last.judged} judged
                    </dd>
                  </>
                )}
                {overview.waiting > 0 && (
                  <>
                    <dt>Waiting to be judged</dt>
                    <dd>{overview.waiting}</dd>
                  </>
                )}
              </dl>
            )}
            {!run.running && last && last.errors.length > 0 && (
              <button className="side-warn with-mark" onClick={() => show("sources")}>
                <CircleAlert size={15} />
                <span>
                  {last.errors.length === 1
                    ? "1 source could not be read"
                    : `${last.errors.length} sources could not be read`}
                </span>
              </button>
            )}
            <button
              className="btn ghost"
              disabled={run.running || overview.sourcesEnabled === 0}
              onClick={() => void start("collect")}
            >
              <RefreshCw size={15} />
              Collect now
            </button>
          </section>

          {brief && <BriefUsage usage={brief.usage} />}

          {briefs.length > 1 && (
            <section className="pane card flush side-card">
              <h3>Earlier briefs</h3>
              <ul className="side-list">
                {briefs.slice(0, 14).map((b) => (
                  <li key={b.day}>
                    <button
                      className="side-row"
                      aria-current={brief?.day === b.day}
                      onClick={() =>
                        api
                          .getBrief(b.id)
                          .then((full) => setOlder(full.day === overview.brief?.day ? null : full), say)
                      }
                    >
                      <span className="side-day">
                        {shortDay(b.day)}
                        <span className="badge">{b.entries}</span>
                      </span>
                      <span className="side-title secondary">{b.headline}</span>
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          )}
        </aside>
      </div>
    </div>
  );
}
