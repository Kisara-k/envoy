import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Settings } from "./digest-types";
import type { Mailbox, ThreadDetail, ThreadPage, ThreadSummary } from "./types";

vi.mock("./api", () => ({
  api: {
    clientReady: vi.fn(async () => true),
    listAccounts: vi.fn(async () => [{ id: "ada@x.org", email: "ada@x.org", needsSignIn: false }]),
    mailbox: vi.fn(async (): Promise<Mailbox> => ({ accountId: "ada@x.org", inboxUnread: 2, labels: [] })),
    listThreads: vi.fn(),
    getThread: vi.fn(),
    modifyThread: vi.fn(),
    getSettings: vi.fn(),
  },
}));

import { api } from "./api";
import { INBOX, useMail } from "./store";

const row = (id: string, over: Partial<ThreadSummary> = {}): ThreadSummary => ({
  accountId: "ada@x.org",
  id,
  historyId: "1",
  subject: `Subject ${id}`,
  senders: ["Bob"],
  snippet: "",
  dateMs: 1000,
  messageCount: 1,
  unread: true,
  starred: false,
  labels: ["INBOX", "UNREAD"],
  ...over,
});

const page = (threads: ThreadSummary[], cursor: string | null = null): ThreadPage => ({
  threads,
  cursor,
  stale: false,
  errors: [],
});

beforeEach(async () => {
  vi.mocked(api.listThreads)
    .mockReset()
    .mockResolvedValue(page([row("a"), row("b")], "next"));
  vi.mocked(api.modifyThread).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.getSettings)
    .mockReset()
    .mockResolvedValue({ readOnly: false } as Settings);
  vi.mocked(api.getThread).mockReset();
  useMail.setState({ view: INBOX, threads: [], openKey: null, detail: null, notice: null, mailboxes: {} });
  await useMail.getState().init();
});

describe("actions", () => {
  it("shows the result at once and keeps it when the server agrees", async () => {
    const [a] = useMail.getState().threads;
    const done = useMail.getState().act(a, "archive");
    expect(useMail.getState().threads.map((t) => t.id)).toEqual(["b"]);
    expect(useMail.getState().mailboxes["ada@x.org"].inboxUnread).toBe(1);
    await done;
    expect(api.modifyThread).toHaveBeenCalledWith("ada@x.org", "a", "archive");
    expect(useMail.getState().threads.map((t) => t.id)).toEqual(["b"]);
    expect(useMail.getState().notice).toBeNull();
  });

  it("puts the row back and says why when the server refuses", async () => {
    vi.mocked(api.modifyThread).mockRejectedValue({ kind: "offline", message: "Could not reach Google" });
    const [a] = useMail.getState().threads;
    await useMail.getState().act(a, "trash");
    expect(useMail.getState().threads.map((t) => t.id)).toEqual(["a", "b"]);
    expect(useMail.getState().mailboxes["ada@x.org"].inboxUnread).toBe(2);
    expect(useMail.getState().notice).toBe("Could not reach Google");
  });

  it("marks read and stars in place", async () => {
    const [a] = useMail.getState().threads;
    await useMail.getState().act(a, "mark_read");
    await useMail.getState().act(useMail.getState().threads[0], "star");
    expect(useMail.getState().threads[0]).toMatchObject({ id: "a", unread: false, starred: true });
  });
});

describe("list", () => {
  it("appends older conversations without repeating or reordering", async () => {
    vi.mocked(api.listThreads).mockResolvedValue(page([row("b"), row("c")]));
    await useMail.getState().loadMore();
    expect(api.listThreads).toHaveBeenLastCalledWith(INBOX, "next");
    expect(useMail.getState().threads.map((t) => t.id)).toEqual(["a", "b", "c"]);
    expect(useMail.getState().cursor).toBeNull();
  });

  it("names accounts that failed and keeps what loaded", async () => {
    vi.mocked(api.listThreads).mockResolvedValue({
      threads: [row("a")],
      cursor: null,
      stale: true,
      errors: [{ accountId: "ada@x.org", kind: "offline", message: "Could not reach Google" }],
    });
    await useMail.getState().refresh();
    const s = useMail.getState();
    expect(s.stale).toBe(true);
    expect(s.errors[0].accountId).toBe("ada@x.org");
    expect(s.threads).toHaveLength(1);
  });
});

describe("read-only mode", () => {
  const detail = { accountId: "ada@x.org", id: "a", messages: [] } as unknown as ThreadDetail;

  it("is on when the setting says so, and then changes nothing in Gmail", async () => {
    vi.mocked(api.getSettings).mockResolvedValue({ readOnly: true } as Settings);
    await useMail.getState().init();
    expect(useMail.getState().readOnly).toBe(true);
    const [a] = useMail.getState().threads;
    await useMail.getState().act(a, "archive");
    expect(api.modifyThread).not.toHaveBeenCalled();
    expect(useMail.getState().threads.map((t) => t.id)).toEqual(["a", "b"]);
    expect(useMail.getState().notice).toMatch(/Read-only mode is on/);
  });

  it("opens an unread conversation without marking it read", async () => {
    vi.mocked(api.getSettings).mockResolvedValue({ readOnly: true } as Settings);
    await useMail.getState().init();
    vi.mocked(api.getThread).mockResolvedValue(detail);
    await useMail.getState().open(useMail.getState().threads[0]);
    expect(api.modifyThread).not.toHaveBeenCalled();
    expect(useMail.getState().threads[0].unread).toBe(true);
  });

  it("stays on when the setting cannot be read", async () => {
    vi.mocked(api.getSettings).mockRejectedValue(new Error("no settings"));
    await useMail.getState().init();
    expect(useMail.getState().readOnly).toBe(true);
  });

  it("marks read on open when it is off", async () => {
    vi.mocked(api.getThread).mockResolvedValue(detail);
    await useMail.getState().open(useMail.getState().threads[0]);
    expect(api.modifyThread).toHaveBeenCalledWith("ada@x.org", "a", "mark_read");
  });
});
