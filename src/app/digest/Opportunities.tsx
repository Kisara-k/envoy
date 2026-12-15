import { useEffect, useMemo, useState } from "react";
import { Target } from "lucide-react";
import { api } from "../../core/api";
import { say, useDigest } from "../../core/digest";
import { daysUntil } from "../../core/digest-format";
import type { Item, OppStatus } from "../../core/digest-types";
import { Facts, StoryTitle } from "./Story";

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
  const version = useDigest((s) => s.overview?.status.last?.finishedMs);
  const [items, setItems] = useState<Item[] | null>(null);
  const [tab, setTab] = useState<Tab>("open");

  useEffect(() => {
    api.listItems({ lane: "opportunity", limit: 200 }).then(setItems, say);
  }, [version]);

  const shown = useMemo(() => {
    // "Open" includes the ones marked interested: they are still open, and still need doing.
    const list = (items ?? []).filter(
      (i) => place(i) === tab || (tab === "open" && place(i) === "interested"),
    );
    // Soonest deadline first; those without a date after, best first.
    return list.sort((a, b) => {
      const da = a.opportunity?.deadline ?? "9999";
      const db = b.opportunity?.deadline ?? "9999";
      return da === db ? (b.score ?? 0) - (a.score ?? 0) : da < db ? -1 : 1;
    });
  }, [items, tab]);

  const set = async (item: Item, status: OppStatus) => {
    const next = item.oppStatus === status ? null : status;
    try {
      await api.setOpportunityStatus(item.id, next);
      setItems((all) => all?.map((i) => (i.id === item.id ? { ...i, oppStatus: next } : i)) ?? null);
    } catch (error) {
      say(error);
    }
  };
  const count = (t: Tab) =>
    (items ?? []).filter((i) => place(i) === t || (t === "open" && place(i) === "interested")).length;

  return (
    <div className="page">
      <div className="page-grid">
        <main className="pane glass brief">
          <header className="page-head">
            <div>
              <h2>Opportunities</h2>
              <p className="muted">
                Contests, hackathons, grants and calls that Envoy judged worth your time.
              </p>
            </div>
          </header>
          <div className="tabs" role="tablist" aria-label="Which opportunities">
            {TABS.map(([name, label]) => (
              <button key={name} role="tab" aria-selected={tab === name} onClick={() => setTab(name)}>
                {label}
                {items && <span className="count">{count(name)}</span>}
              </button>
            ))}
          </div>
          {items === null ? (
            <div className="skeleton" aria-busy="true">
              <i />
              <i />
            </div>
          ) : shown.length === 0 ? (
            <div className="empty">
              <Target size={34} />
              <h2>{tab === "open" ? "No open opportunities" : "Nothing here"}</h2>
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
                    <div className="choice" role="group" aria-label="Your decision">
                      {(
                        [
                          ["interested", "Interested"],
                          ["applied", "Applied"],
                          ["dismissed", "Not for me"],
                        ] as [OppStatus, string][]
                      ).map(([status, label]) => (
                        <button
                          key={status}
                          aria-pressed={item.oppStatus === status}
                          onClick={() => void set(item, status)}
                        >
                          {label}
                        </button>
                      ))}
                    </div>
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
                    <span className="tag">
                      <span>{item.sourceName}</span>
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
