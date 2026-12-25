// Puts the record of changes into words: what a stored value holds, and which changes belong
// together.
import type { ChangeEntry, Origin, RequestState } from "../../core/assist-types";

/** Who made a change; a connected agent by its name. */
export function who(origin: Origin): string {
  if (origin === "owner") return "You";
  if (origin === "assistant") return "Assistant";
  return origin.slice("agent:".length) || "An agent";
}

export const STATES: Record<RequestState, string> = {
  waiting: "Waiting in line",
  working: "Working",
  needs_answer: "Needs your answer",
  needs_approval: "Needs your approval",
  review_ready: "Done",
  done: "Done",
  stopped: "Stopped",
};

const FIELDS: Record<string, string> = {
  readOnly: "Read-only mode",
  franziskaAccess: "Franziska's access",
  autostart: "Start with Windows",
  keepInTray: "Keep in the tray",
  notify: "Notifications",
  briefTime: "Brief time",
  collectEveryMin: "Collect every (minutes)",
  judgeLimit: "Stories judged a day",
  xDailyReads: "X posts read a day",
  keepDays: "Days stories are kept",
  kind: "Kind",
  name: "Name",
  enabled: "Switched on",
  everyMin: "Read every (minutes)",
  laneHint: "Lane",
  target: "Address",
  minPoints: "Minimum points",
  groups: "Group chats",
  mark: "Mark",
  important: "Important",
  oppStatus: "Opportunity status",
  sourceId: "Source number",
  query: "Search words",
  lane: "Lane",
  savedOnly: "Saved only",
  importantOnly: "Important only",
  deadlineWithinDays: "Deadline within (days)",
  condition: "Condition",
};

const label = (key: string) => FIELDS[key] ?? key;

/** The fields of a stored value, with those of a source's collection options among them. */
function fields(text: string | null): Map<string, unknown> | null {
  if (text === null) return null;
  try {
    const value: unknown = JSON.parse(text);
    if (!value || typeof value !== "object" || Array.isArray(value)) return null;
    const out = new Map<string, unknown>();
    for (const [key, field] of Object.entries(value)) {
      if (key === "config" && field && typeof field === "object")
        for (const [inner, v] of Object.entries(field)) out.set(inner, v);
      else out.set(key, field);
    }
    return out;
  } catch {
    return null;
  }
}

const empty = (value: unknown) => value === null || value === undefined || value === "" || value === false;

export function words(value: unknown): string {
  if (value === true) return "Yes";
  if (value === false) return "No";
  if (value === null || value === undefined || value === "") return "None";
  if (Array.isArray(value)) return value.join(", ");
  if (typeof value === "object") return JSON.stringify(value);
  return String(value).replace(/_/g, " ");
}

export interface FieldRow {
  field: string;
  before: string;
  after: string;
}

/**
 * The fields that differ between two stored values. When one side did not exist, the fields of the
 * other that say something. Null when the values are plain text.
 */
export function fieldRows(before: string | null, after: string | null): FieldRow[] | null {
  const old = fields(before);
  const next = fields(after);
  if ((before !== null && !old) || (after !== null && !next)) return null;
  if (!old && !next) return [];
  const keys = [...new Set([...(old?.keys() ?? []), ...(next?.keys() ?? [])])];
  return keys
    .filter((key) =>
      old && next
        ? JSON.stringify(old.get(key)) !== JSON.stringify(next.get(key))
        : !empty((old ?? next)!.get(key)),
    )
    .map((key) => ({
      field: label(key),
      before: old ? words(old.get(key)) : "Not there",
      after: next ? words(next.get(key)) : "Not there",
    }));
}

export interface Group {
  key: number;
  request: number | null;
  entries: ChangeEntry[];
}

/** Neighbouring changes of one request, keeping the order. */
export function groups(entries: ChangeEntry[]): Group[] {
  const out: Group[] = [];
  for (const entry of entries) {
    const last = out[out.length - 1];
    if (last && entry.request !== null && last.request === entry.request) last.entries.push(entry);
    else out.push({ key: entry.id, request: entry.request, entries: [entry] });
  }
  return out;
}

/** What an Undo over these changes is: to be pressed, done, or not offered. */
export function undoOf(entries: ChangeEntry[]): "open" | "done" | "none" {
  if (entries.some((e) => e.undoable)) return "open";
  return entries.every((e) => e.undoneBy !== null) ? "done" : "none";
}
