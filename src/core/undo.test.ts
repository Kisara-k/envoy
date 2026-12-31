import { beforeEach, expect, it, vi } from "vitest";
import type { ChangeEntry, Undone } from "./assist-types";

vi.mock("./api", () => ({ api: { historyChanges: vi.fn(), historyUndoChange: vi.fn() } }));
vi.mock("../theme-kit/ui/toast", () => ({ toast: vi.fn() }));

import { toast } from "../theme-kit/ui/toast";
import { api } from "./api";
import { undoOf, undoWith } from "./undo";

const change = (over: Partial<ChangeEntry> = {}) => ({ id: 7, undoable: true, ...over }) as ChangeEntry;
const outcome = (over: Partial<Undone> = {}): Undone => ({
  request: 8,
  undone: [7],
  conflicts: [],
  failed: [],
  notes: [],
  ...over,
});

beforeEach(() => {
  vi.mocked(api.historyChanges).mockReset().mockResolvedValue([change()]);
  vi.mocked(api.historyUndoChange).mockReset().mockResolvedValue(outcome());
  vi.mocked(toast).mockReset();
});

it("takes back the newest change to the target and passes on what does not come back", async () => {
  vi.mocked(api.historyUndoChange).mockResolvedValue(outcome({ notes: ["Its stories are gone."] }));
  const undo = await undoOf("source", 3);
  expect(api.historyChanges).toHaveBeenCalledWith({ target: { kind: "source", id: "3" }, limit: 1 });
  await undo?.();
  expect(api.historyUndoChange).toHaveBeenCalledWith(7);
  expect(toast).toHaveBeenCalledWith("Its stories are gone.", "info");
});

it("offers none when the change cannot be undone or the record cannot be read", async () => {
  vi.mocked(api.historyChanges).mockResolvedValueOnce([change({ undoable: false })]);
  expect(await undoOf("source", 3)).toBeNull();
  vi.mocked(api.historyChanges).mockRejectedValueOnce({ kind: "store", message: "busy" });
  expect(await undoOf("source", 3)).toBeNull();
});

it("fails with a message that can be shown", async () => {
  vi.mocked(api.historyUndoChange).mockResolvedValue(outcome({ undone: [] }));
  await expect((await undoOf("source", 3))!()).rejects.toThrow(/changed again since/);
  await expect(
    undoWith(() => Promise.reject({ kind: "offline", message: "No connection" }))(),
  ).rejects.toThrow("No connection");
});
