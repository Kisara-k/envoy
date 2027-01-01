import type { AssistApi } from "./assist-types";
import type { DigestApi, Item } from "./digest-types";

// Mirrors crates/mail/src/model.rs. Change both together.

export interface Account {
  id: string;
  email: string;
  needsSignIn: boolean;
}

export interface View {
  account: string | null;
  label: string | null;
  query: string | null;
}

export interface ThreadSummary {
  accountId: string;
  id: string;
  historyId: string;
  subject: string;
  senders: string[];
  snippet: string;
  dateMs: number;
  messageCount: number;
  unread: boolean;
  starred: boolean;
  labels: string[];
}

export interface AccountError {
  accountId: string;
  kind: string;
  message: string;
}

export interface ThreadPage {
  threads: ThreadSummary[];
  cursor: string | null;
  stale: boolean;
  errors: AccountError[];
}

export interface Address {
  name: string;
  email: string;
}

export interface Attachment {
  filename: string;
  mimeType: string;
  size: number;
}

export interface Message {
  id: string;
  from: Address;
  to: Address[];
  cc: Address[];
  dateMs: number;
  snippet: string;
  bodyHtml: string | null;
  bodyText: string | null;
  remoteBlocked: boolean;
  attachments: Attachment[];
  unread: boolean;
  labels: string[];
}

export interface ThreadDetail {
  accountId: string;
  id: string;
  historyId: string;
  subject: string;
  messages: Message[];
}

export interface Label {
  id: string;
  name: string;
  system: boolean;
}

export interface Mailbox {
  accountId: string;
  inboxUnread: number;
  labels: Label[];
}

export type Action =
  | "mark_read"
  | "mark_unread"
  | "star"
  | "unstar"
  | "archive"
  | "move_to_inbox"
  | "trash"
  /** Out of the bin and into the inbox. */
  | "restore"
  /** Out of the bin and back to where "trash" took it from. */
  | "undo_trash";

/** What a failed call rejects with. `kind` is stable; `message` is written for the owner. */
export interface AppError {
  kind:
    | "needs_client"
    | "needs_sign_in"
    | "offline"
    | "rate_limited"
    | "not_found"
    | "cancelled"
    | "read_only"
    | "other";
  message: string;
}

export function messageOf(error: unknown): string {
  if (error && typeof error === "object" && "message" in error) return String((error as AppError).message);
  return String(error);
}

export interface MailApi {
  clientReady(): Promise<boolean>;
  setClient(text: string, secret: string | null): Promise<void>;
  signIn(hint: string | null): Promise<Account>;
  cancelSignIn(): Promise<void>;
  listAccounts(): Promise<Account[]>;
  removeAccount(account: string): Promise<void>;
  mailbox(account: string): Promise<Mailbox>;
  listThreads(view: View, cursor: string | null): Promise<ThreadPage>;
  getThread(account: string, thread: string, showRemote: boolean): Promise<ThreadDetail>;
  modifyThread(account: string, thread: string, action: Action): Promise<void>;
  openLink(url: string): Promise<void>;
}

/** What another program asked the window to show. Mirrors `OpenTarget` in crates/assist/src/link.rs. */
export interface OpenTarget {
  what: "item" | "setting" | "history" | "request";
  /** The setting's name or the request's id. */
  id: string | null;
  item: Item | null;
}

export interface ShellApi {
  /** What was last asked to be shown, once; null when there is nothing. */
  takeOpen(): Promise<OpenTarget | null>;
  onOpen(listener: () => void): Promise<() => void>;
  /** Whether the page holds something typed that is not sent or saved yet. */
  setUnsaved(on: boolean): Promise<void>;
}

export type Api = MailApi & DigestApi & AssistApi & ShellApi;
