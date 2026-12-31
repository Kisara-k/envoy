import { useEffect, useMemo, useState } from "react";
import { CircleAlert, ListFilter, Target } from "lucide-react";
import { api } from "../../core/api";
import { say, useList } from "../../core/digest";
import { daysUntil } from "../../core/digest-format";
import type { Item, Lane, OppStatus, ViewFilter } from "../../core/digest-types";
import { undoWith } from "../../core/undo";
import { toast } from "../../theme-kit/ui/toast";
import { ToggleBar } from "../../theme-kit/ui/ToggleBar";
import { Facts, StoryTitle } from "./Story";

const LANE_WORDS: Record<Lane, string> = {
  knowledge: "knowledge",
  opportunity: "opportunities",
  mail: "mail",
  none: "set aside",
};

/** What a saved filter asks for, in words. */
function describe(filter: ViewFilter, source: string | undefined): string {
  return [
    filter.condition && `"${filter.condition}"`,
    filter.query && `with the words "${filter.query}"`,
    filter.sourceId !== null && `from ${source ?? "one source"}`,
    filter.lane && `${LANE_WORDS[filter.lane]} only`,
    filter.savedOnly && "saved only",
    filter.importantOnly && "important only",
    filter.deadlineWithinDays !== null && `deadline within ${filter.deadlineWithinDays} days`,
  ]
    .filter(Boolean)
    .join(", ");
}

/** The removable line above a filtered list, with what is still being checked or could not be. */
export function FilterLine({ list }: { list: ReturnType<typeof useList> }) {
  const { filter, result, loading, clear, retry } = list;
  const [source, setSource] = useState<string>();
  const sourceId = filter?.sourceId;
  useEffect(() => {
    if (sourceId) api.listSources().then((all) => setSource(all.find((s) => s.id === sourceId)?.name), say);
  }, [sourceId]);
  if (!filter) return null;
  return (
    <div className="filter-line">
      <ListFilter size={15} aria-hidden="true" />
      <p>
        <b>Filtered:</b> {describe(filter, source)}
        <span className="secondary" role="status">
          {filter.condition && loading ? " Checking stories" : ""}
          {!loading && result?.limited ? " Only the newest matching stories were checked." : ""}
        </span>
      </p>
      <button className="btn ghost" onClick={clear}>
        Clear filter
      </button>
      {!loading && result?.problem && (
        <p className="filter-problem with-mark" role="alert">
          <CircleAlert size={14} aria-hidden="true" />
          <span>
            {result.unchecked} {result.unchecked === 1 ? "story is" : "stories are"} hidden because they could
            not be checked. {result.problem}
          </span>
          <button className="link" onClick={retry}>
            Try again
          </button>
        </p>
      )}
    </div>
  );
}

export function LoadError({ message, retry }: { message: string; retry: () => void }) {
  return (
    <div className="empty" role="alert">
      <CircleAlert />
      <h2 className="empty-title">This could not be loaded</h2>
      <p>{message}</p>
      <button className="btn" onClick={retry}>
        Try again
      </button>
    </div>
  );
}

/** Shown when a saved filter leaves a list without anything. */
export function NothingMatches({ clear }: { clear: () => void }) {
  return (
    <div className="empty">
      <ListFilter />
      <h2 className="empty-title">Nothing matches the filter</h2>
      <p>Clear it to see the whole list again.</p>
      <button className="btn" onClick={clear}>
        Clear filter
      </button>
    </div>
  );
}

const DECISIONS: { value: OppStatus; label: string }[] = [
  { value: "interested", label: "Interested" },
  { value: "applied", label: "Applied" },
  { value: "dismissed", label: "Not for me" },
];

type Tab = "open" | "interested" | "applied" | "passed";
const TABS: [Tab, string][] = [
  ["open", "Open"],
  ["interested", "Interested"],
  ["applied", "Applied"],
  ["passed", "Passed or dismissed"],
];

const passed = (item: Item) =>
  Boolean(item.opportunity?.deadline && daysUntil(item.opportunity.deadline) < 0);

function place(item: Item): Tab {
  if (item.oppStatus === "applied") return "applied";
  if (item.oppStatus === "dismissed" || passed(item)) return "passed";
  return item.oppStatus === "interested" ? "interested" : "open";
}

export function Opportunities() {
  const list = useList("opportunities", { limit: 200 });
  const items = list.result?.items ?? null;
  const [tab, setTab] = useState<Tab>("open");

  const shown = useMemo(() => {
    // "Open" includes the ones marked interested: they are still open, and still need doing.
    const found = (items ?? []).filter(
      (i) => place(i) === tab || (tab === "open" && place(i) === "interested"),
    );
    // Soonest deadline first; those without a date after, best first.
    return found.sort((a, b) => {
      const da = a.opportunity?.deadline ?? "9999";
      const db = b.opportunity?.deadline ?? "9999";
      return da === db ? (b.score ?? 0) - (a.score ?? 0) : da < db ? -1 : 1;
    });
  }, [items, tab]);

  const set = async (item: Item, status: OppStatus) => {
    const was = item.oppStatus;
    const next = item.oppStatus === status ? null : status;
    try {
      await api.setOpportunityStatus(item.id, next);
      // One that leaves the list shown can be put back from the notification.
      const to = place({ ...item, oppStatus: next });
      if (to !== tab && !(tab === "open" && to === "interested"))
        toast(`Moved to ${TABS.find(([value]) => value === to)![1]}`, "success", {
          undo: undoWith(() => api.setOpportunityStatus(item.id, was)),
        });
    } catch (error) {
      say(error);
    }
  };
  const count = (t: Tab) =>
    (items ?? []).filter((i) => place(i) === t || (t === "open" && place(i) === "interested")).length;

  return (
    <div className="page">
      <div className="page-grid">
        <main className="pane card flush brief">
          <header className="page-head">
            <div>
              <h2>Opportunities</h2>
              <p className="secondary">
                Contests, hackathons, grants and calls that Envoy judged worth your time.
              </p>
            </div>
          </header>
          <div>
            <ToggleBar
              aria-label="Which opportunities"
              value={tab}
              onChange={setTab}
              options={TABS.map(([value, label]) => ({
                value,
                label: items ? `${label} ${count(value)}` : label,
              }))}
            />
          </div>
          <FilterLine list={list} />
          {list.failed ? (
            <LoadError message={list.failed} retry={list.retry} />
          ) : items === null ? (
            <div className="skeleton" aria-busy="true">
              <i />
              <i />
            </div>
          ) : items.length === 0 && list.filter ? (
            <NothingMatches clear={list.clear} />
          ) : shown.length === 0 ? (
            <div className="empty">
              <Target />
              <h2 className="empty-title">{tab === "open" ? "No open opportunities" : "Nothing here"}</h2>
              <p>
                {tab === "open"
                  ? "Envoy lists an opportunity here when one of your sources carries it and it fits your profile. Sources such as Devpost or an events page you watch bring the most."
                  : "Opportunities move here as you mark them."}
              </p>
            </div>
          ) : (
            <ol className="entries">
              {shown.map((item) => (
                <li key={item.id} className="entry">
                  <div className="entry-head">
                    <StoryTitle title={item.title} url={item.url} />
                    <ToggleBar
                      aria-label="Your decision"
                      value={item.oppStatus ?? undefined}
                      options={DECISIONS}
                      onChange={(status) => void set(item, status)}
                    />
                  </div>
                  {item.summary && <p className="blurb">{item.summary}</p>}
                  {item.why && (
                    <p className="why">
                      <b>Why</b>
                      {item.why}
                    </p>
                  )}
                  {item.opportunity && <Facts opportunity={item.opportunity} />}
                  <div className="entry-foot">
                    <span className="badge tag">
                      <span className="truncate">{item.sourceName}</span>
                    </span>
                  </div>
                </li>
              ))}
            </ol>
          )}
        </main>
      </div>
    </div>
  );
}
