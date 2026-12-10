import { FileText, Inbox, Mails, Send, ShieldAlert, Star, Trash2 } from "lucide-react";
import type { View } from "../core/types";

/** Gmail's own folders, in the order the sidebar shows them. `label: null` is all mail. */
export const FOLDERS = [
  { label: "INBOX", name: "Inbox", icon: Inbox },
  { label: "STARRED", name: "Starred", icon: Star },
  { label: "SENT", name: "Sent", icon: Send },
  { label: "DRAFT", name: "Drafts", icon: FileText },
  { label: null, name: "All mail", icon: Mails },
  { label: "SPAM", name: "Spam", icon: ShieldAlert },
  { label: "TRASH", name: "Bin", icon: Trash2 },
] as const;

/** The heading of the list for a view. */
export function titleOf(view: View, labelName?: string): string {
  if (view.query) return `Results for "${view.query}"`;
  return FOLDERS.find((f) => f.label === view.label)?.name ?? labelName ?? "Label";
}
