import type { Action, ThreadSummary, View } from "./types";

export const keyOf = (t: { accountId: string; id: string }) => `${t.accountId}/${t.id}`;

/** Adds a page of older conversations below the list, skipping any that are already shown. */
export function appendPage(shown: ThreadSummary[], page: ThreadSummary[]): ThreadSummary[] {
  const seen = new Set(shown.map(keyOf));
  return [...shown, ...page.filter((t) => !seen.has(keyOf(t)))];
}

/** Whether a conversation leaves the list of this view once the action is done. */
export function leavesView(view: View, action: Action): boolean {
  if (action === "trash") return view.label !== "TRASH";
  if (action === "restore") return view.label === "TRASH";
  if (action === "move_to_inbox") return view.label === "SPAM";
  if (action === "archive") return view.label === "INBOX";
  if (action === "unstar") return view.label === "STARRED";
  if (action === "mark_read") return view.query?.includes("is:unread") ?? false;
  return false;
}

/** The list as it will look once the action has been applied, shown before the server answers. */
export function applyAction(
  threads: ThreadSummary[],
  view: View,
  key: string,
  action: Action,
): ThreadSummary[] {
  if (leavesView(view, action)) return threads.filter((t) => keyOf(t) !== key);
  return threads.map((t) => {
    if (keyOf(t) !== key) return t;
    switch (action) {
      case "mark_read":
        return { ...t, unread: false };
      case "mark_unread":
        return { ...t, unread: true };
      case "star":
        return { ...t, starred: true };
      case "unstar":
        return { ...t, starred: false };
      default:
        return t;
    }
  });
}

/** How the unread count of an account's inbox changes when the action is applied to a conversation. */
export function unreadChange(thread: ThreadSummary, action: Action): number {
  const inInbox = thread.labels.includes("INBOX");
  if (action === "mark_read" && thread.unread && inInbox) return -1;
  if (action === "mark_unread" && !thread.unread && inInbox) return 1;
  if ((action === "archive" || action === "trash") && thread.unread && inInbox) return -1;
  return 0;
}
