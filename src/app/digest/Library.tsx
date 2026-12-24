import { useEffect, useState } from "react";
import { LibraryBig, Search, X } from "lucide-react";
import { api } from "../../core/api";
import { say, useDigest, useList } from "../../core/digest";
import type { Lane, Source } from "../../core/digest-types";
import { shortDate } from "../../core/format";
import { Select } from "../../theme-kit/ui/Combobox";
import { ToggleBar } from "../../theme-kit/ui/ToggleBar";
import { FilterLine, LoadError, NothingMatches } from "./Opportunities";
import { Marks, StoryTitle } from "./Story";

const PAGE = 40;
type Show = "relevant" | "knowledge" | "opportunity" | "mail" | "saved" | "all";
const SHOWS: { value: Show; label: string }[] = [
  { value: "relevant", label: "Relevant" },
  { value: "knowledge", label: "Knowledge" },
  { value: "opportunity", label: "Opportunities" },
  { value: "mail", label: "Mail" },
  { value: "saved", label: "Saved" },
  { value: "all", label: "Everything" },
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
        <main className="pane card brief">
          <header className="page-head">
            <div>
              <h2>Library</h2>
              <p className="secondary">Everything Envoy collected, with what it made of each story.</p>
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
                className="input"
                value={text}
                onChange={(e) => setText(e.target.value)}
                placeholder="Search stories"
                aria-label="Search stories"
              />
              {text && (
                <button
                  type="button"
                  className="btn ghost icon small clear"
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
            <Select
              aria-label="Source"
              value={String(sourceId)}
              onChange={(id) => setSourceId(Number(id))}
              options={[
                { value: "0", label: "All sources" },
                ...sources.map((s) => ({ value: String(s.id), label: s.name })),
              ]}
            />
          </div>
          <div>
            <ToggleBar aria-label="Which stories" value={show} options={SHOWS} onChange={setShow} />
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
                        <span className="badge tag">
                          <span>{item.sourceName}</span>
                        </span>
                        {item.lane ? (
                          <span className="lane" data-lane={item.lane}>
                            {LANES[item.lane]}
                          </span>
                        ) : (
                          <span className="secondary">Not judged yet</span>
                        )}
                        {item.score !== null && item.lane !== "none" && (
                          <span className="secondary" data-tooltip={item.why || undefined}>
                            Score {item.score}
                          </span>
                        )}
                        {item.lane === "none" && item.why && (
                          <span className="secondary reason">{item.why}</span>
                        )}
                        <span className="secondary when">{shortDate(item.publishedMs ?? item.foundMs)}</span>
                      </div>
                    </div>
                    <Marks item={item} />
                  </li>
                ))}
              </ol>
              {list.result?.more && (
                <button
                  className="btn ghost more"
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
