// Pieces every list of stories shares: the title that opens the source, the marks, the facts of
// an opportunity.
import { Bookmark, CircleCheck, CircleHelp, MessagesSquare, ThumbsDown, ThumbsUp, X } from "lucide-react";
import { api } from "../../core/api";
import { useDigest } from "../../core/digest";
import { deadlineText, daysUntil, shortDay } from "../../core/digest-format";
import type { Item, Opportunity } from "../../core/digest-types";

export const open = (url: string | null) => url && void api.openLink(url);

export function StoryTitle({ title, url }: { title: string; url: string | null }) {
  return url ? (
    <button className="story-title" onClick={() => open(url)} data-tooltip="Open the source in your browser">
      {title}
    </button>
  ) : (
    <span className="story-title">{title}</span>
  );
}

/** Save, more like this, less like this, dismiss. The same four everywhere a story is shown. */
export function Marks({ item }: { item: Item }) {
  const mark = useDigest((s) => s.mark);
  useDigest((s) => s.version);
  const button = (name: "saved" | "more" | "less" | "dismissed", label: string, Icon: typeof Bookmark) => (
    <button
      className="btn ghost icon"
      aria-label={label}
      aria-pressed={item.mark === name}
      data-tooltip={label}
      onClick={() => void mark(item, name)}
    >
      <Icon size={16} />
    </button>
  );
  return (
    <div className="marks">
      {item.discussion && (
        <button
          className="btn ghost icon"
          aria-label="Open the discussion"
          data-tooltip="Open the discussion"
          onClick={() => open(item.discussion)}
        >
          <MessagesSquare size={16} />
        </button>
      )}
      {button("saved", "Save", Bookmark)}
      {button("more", "More like this", ThumbsUp)}
      {button("less", "Less like this", ThumbsDown)}
      {button("dismissed", "Dismiss", X)}
    </div>
  );
}

export function Deadline({ opportunity }: { opportunity: Opportunity }) {
  if (!opportunity.deadline) return <span className="secondary">Not stated</span>;
  const days = daysUntil(opportunity.deadline);
  return (
    <span className="deadline" data-soon={days >= 0 && days <= 7} data-passed={days < 0}>
      <b>{shortDay(opportunity.deadline)}</b>
      <span>{deadlineText(opportunity.deadline)}</span>
      {opportunity.checked ? (
        <span className="basis ok" data-tooltip="Envoy found this date on the opportunity's own page">
          <CircleCheck size={13} />
          Read on its page
        </span>
      ) : (
        <span
          className="basis"
          data-tooltip="Taken from a listing or summary. Check the page before relying on it"
        >
          <CircleHelp size={13} />
          Not confirmed
        </span>
      )}
    </span>
  );
}

export function Facts({ opportunity }: { opportunity: Opportunity }) {
  const rows: [string, string][] = [
    ["Open to", opportunity.eligibility],
    ["Where", opportunity.mode],
    ["Team", opportunity.team],
    ["Prize", opportunity.prize],
    ["Cost", opportunity.cost],
    ["By", opportunity.organizer],
  ];
  return (
    <dl className="facts">
      <dt>Deadline</dt>
      <dd>
        <Deadline opportunity={opportunity} />
      </dd>
      {rows
        .filter(([, value]) => value)
        .map(([name, value]) => (
          <div key={name} className="fact">
            <dt>{name}</dt>
            <dd>{value}</dd>
          </div>
        ))}
    </dl>
  );
}
