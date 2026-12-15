import { useEffect, useRef, useState } from "react";
import { LibraryBig, Search, X } from "lucide-react";
import { api } from "../../core/api";
import { say, useDigest } from "../../core/digest";
import type { Item, ItemFilter, Lane, Source } from "../../core/digest-types";
import { shortDate } from "../../core/format";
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
  const run = useDigest((s) => s.overview?.status.last?.finishedMs);
  const [show, setShow] = useState<Show>("relevant");
  const [text, setText] = useState("");
  const [query, setQuery] = useState("");
  const [sourceId, setSourceId] = useState(0);
  const [sources, setSources] = useState<Source[]>([]);
  const [items, setItems] = useState<Item[] | null>(null);
  const [more, setMore] = useState(false);
  const request = useRef(0);

  useEffect(() => {
    api.listSources().then(setSources, say);
  }, []);

  const filter = (offset: number): ItemFilter => ({
    lane: show === "knowledge" || show === "opportunity" || show === "mail" ? show : null,
    mark: show === "saved" ? "saved" : null,
    relevantOnly: show === "relevant",
    sourceId: sourceId || null,
    query: query || null,
    limit: PAGE,
    offset,
  });

  useEffect(() => {
    const mine = ++request.current;
    setItems(null);
    api.listItems(filter(0)).then((found) => {
      if (mine !== request.current) return;
      setItems(found);
      setMore(found.length === PAGE);
    }, say);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [show, query, sourceId, run]);

  const loadMore = async () => {
    try {
      const found = await api.listItems(filter(items?.length ?? 0));
      setItems((have) => [...(have ?? []), ...found]);
      setMore(found.length === PAGE);
    } catch (error) {
      say(error);
    }
  };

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

          {items === null ? (
            <div className="skeleton" aria-busy="true">
              <i />
              <i />
            </div>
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
              {more && (
                <button className="btn quiet more" onClick={() => void loadMore()}>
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
