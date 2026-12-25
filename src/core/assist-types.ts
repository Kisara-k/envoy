// Requests to the Assistant and the record of changes. Mirrors `RequestView` in crates/assist and
// the types of crates/digest/src/history.rs; change them together.

export type RequestState =
  "waiting" | "working" | "needs_answer" | "needs_approval" | "review_ready" | "done" | "stopped";

/** Who asked for something; a connected agent by the name it gave, `agent` when it gave none. */
export type Origin = "owner" | "assistant" | "agent" | `agent:${string}`;

export interface Question {
  id: string;
  kind: "fact" | "choice" | "approval";
  /** For an approval it says exactly what is affected. */
  text: string;
  options: string[];
}

export interface FollowUp {
  text: string;
  userWords: string;
  origin: Origin;
  at: string;
}

export interface RequestView {
  id: number;
  text: string;
  userWords: string;
  origin: Origin;
  followUps: FollowUp[];
  state: RequestState;
  /** Short lines saying what was done, oldest first. */
  progress: string[];
  stepsDone: number;
  summary: string | null;
  answer: string | null;
  question: Question | null;
  error: { kind: string; message: string } | null;
  /** The request in the record of changes. */
  journal: number | null;
  changes: number;
  undone: number;
  /** Not undone and erased, so they never can be. */
  erased: number;
  created: string;
  updated: string;
}

export interface Target {
  kind: string;
  id: string;
}

export interface ChangeEntry {
  id: number;
  request: number | null;
  at: string;
  origin: Origin;
  label: string;
  target: Target;
  /** What happened to what, in words. */
  what: string;
  /** JSON, or plain text for the profile; null when it did not exist or was erased. */
  before: string | null;
  after: string | null;
  undoes: number | null;
  undoneBy: number | null;
  erased: boolean;
  /** Whether it can be undone now. No longer once it is undone. */
  undoable: boolean;
  /** Why it cannot be undone, or what undo does not bring back. */
  undoNote: string | null;
}

export interface ChangeQuery {
  request?: number;
  target?: Target;
  before?: number;
  limit?: number;
}

export interface ProfileVersion {
  change: number;
  at: string;
  origin: Origin;
  label: string;
  content: string | null;
  erased: boolean;
}

/** A thing changed again since the change being undone. */
export interface Conflict {
  change: number;
  target: Target;
  current: string | null;
  wanted: string | null;
}

export type Keep = "current" | "wanted";

export interface Undone {
  request: number;
  undone: number[];
  conflicts: Conflict[];
  failed: { change: number; message: string }[];
  notes: string[];
}

export interface AssistApi {
  assistRequests(limit: number): Promise<RequestView[]>;
  assistSubmit(text: string): Promise<RequestView>;
  assistFollowUp(id: number, text: string): Promise<RequestView>;
  assistAnswer(id: number, questionId: string, text: string): Promise<RequestView>;
  assistCancel(id: number): Promise<RequestView>;
  assistResume(id: number): Promise<RequestView>;
  historyChanges(query: ChangeQuery): Promise<ChangeEntry[]>;
  historyProfileVersions(): Promise<ProfileVersion[]>;
  historyUndoChange(id: number): Promise<Undone>;
  historyUndoSome(ids: number[]): Promise<Undone>;
  historyUndoRequest(request: number): Promise<Undone>;
  historyResolve(conflict: Conflict, keep: Keep): Promise<string[]>;
  historyRestoreProfile(change: number): Promise<Undone>;
  historyErase(change: number, confirmed: boolean): Promise<void>;
  onRequests(listener: (id: number) => void): Promise<() => void>;
}
