import { useEffect, useState } from "react";
import { LibraryBig, Search, X } from "lucide-react";
import { api } from "../../core/api";
import { say, useDigest, useList } from "../../core/digest";
import type { Lane, Source } from "../../core/digest-types";
import { shortDate } from "../../core/format";
import { FilterLine, LoadError, NothingMatches } from "./Opportunities";
import { Marks, StoryTitle } from "./Story";

const PAGE = 40;
type Show = "relevant" | "knowledge" | "opportunity" | "mail" | "saved" | "all";
const SHOWS: [Show, string][] = [
  ["relevant", "Relevant"],
  ["knowledge", "Knowledge"],
  ["opportunity", "Opportunities"],
  ["mail", "Mail"],
  ["saved", "Saved"],
  ["all", "Everything"],
];
const LANES: Record<Lane, string> = {
  knowledge: "Knowledge",
  opportunity: "Opportunity",
  mail: "Mail",
  none: "Set aside",
};

export function Library() {
  const version = useDigest((s) => s.version);
  const [show, setShow] = useState<Show>("relevant");
  const [text, setText] = useState("");
  const [query, setQuery] = useState("");
  const [sourceId, setSourceId] = useState(0);
  const [sources, setSources] = useState<Source[]>([]);
  const [pages, setPages] = useState(1);
  const list = useList(
    "library",
    {
      lane: show === "knowledge" || show === "opportunity" || show === "mail" ? show : null,
      mark: show === "saved" ? "saved" : null,
      relevantOnly: show === "relevant",
      sourceId: sourceId || null,
      query: query || null,
      limit: PAGE,
    },
    pages,
  );
  const items = list.result?.items ?? null;

  useEffect(() => {
    api.listSources().then(setSources, say);
  }, [version]);
  useEffect(() => setPages(1), [show, query, sourceId]);

  return (
    <div className="page">
      <div className="page-grid">
        <main className="pane glass brief">
          <header className="page-head">
            <div>
              <h2>Library</h2>
              <p className="muted">Everything Envoy collected, with what it made of each story.</p>
            </div>
          </header>
          <div className="filters">
            <form
              className="search"
              role="search"
              onSubmit={(e) => {
                e.preventDefault();
                setQuery(text.trim());
              }}
            >
              <Search size={16} />
              <input
                value={text}
                onChange={(e) => setText(e.target.value)}
                placeholder="Search stories"
                aria-label="Search stories"
              />
              {text && (
                <button
                  type="button"
                  className="icon-btn clear"
                  aria-label="Clear search"
                  onClick={() => {
                    setText("");
                    setQuery("");
                  }}
                >
                  <X size={15} />
                </button>
              )}
            </form>
            <label className="select">
              <span className="sr-only">Source</span>
              <select value={sourceId} onChange={(e) => setSourceId(Number(e.target.value))}>
                <option value={0}>All sources</option>
                {sources.map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.name}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <div className="tabs" role="tablist" aria-label="Which stories">
            {SHOWS.map(([name, label]) => (
              <button key={name} role="tab" aria-selected={show === name} onClick={() => setShow(name)}>
                {label}
              </button>
            ))}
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
          ) : items.length === 0 ? (
            <div className="empty">
              <LibraryBig size={34} />
              <h2>{query ? "No stories match" : "Nothing here yet"}</h2>
              <p>
                {query
                  ? "Try fewer words, or look under Everything."
                  : "Stories appear here after Envoy has collected from your sources."}
              </p>
            </div>
          ) : (
            <>
              <ol className="stories">
                {items.map((item) => (
                  <li key={item.id} className="story" data-aside={item.lane === "none"}>
                    <div className="story-main">
                      <StoryTitle title={item.title || "(no title)"} url={item.url} />
                      <p className="blurb">{item.summary || item.excerpt}</p>
                      <div className="entry-foot">
                        <span className="tag">
                          <span>{item.sourceName}</span>
                        </span>
                        {item.lane ? (
                          <span className="lane" data-lane={item.lane}>
                            {LANES[item.lane]}
                          </span>
                        ) : (
                          <span className="muted">Not judged yet</span>
                        )}
                        {item.score !== null && item.lane !== "none" && (
                          <span className="muted" data-tip={item.why || undefined}>
                            Score {item.score}
                          </span>
                        )}
                        {item.lane === "none" && item.why && <span className="muted reason">{item.why}</span>}
                        <span className="muted when">{shortDate(item.publishedMs ?? item.foundMs)}</span>
                      </div>
                    </div>
                    <Marks item={item} />
                  </li>
                ))}
              </ol>
              {list.result?.more && (
                <button
                  className="btn quiet more"
                  disabled={list.loading}
                  onClick={() => setPages(pages + 1)}
                >
                  Show more
                </button>
              )}
            </>
          )}
        </main>
      </div>
    </div>
  );
}
