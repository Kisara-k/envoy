import { beforeEach, expect, it, vi } from "vitest";
import type { Action, ThreadSummary } from "../core/types";

const mail = { act: vi.fn(async () => true), refresh: vi.fn(async () => {}) };
vi.mock("../core/store", () => ({ useMail: { getState: () => mail } }));
vi.mock("../theme-kit/ui/toast", () => ({ toast: vi.fn() }));

import { toast } from "../theme-kit/ui/toast";
import { act } from "./act";

const thread = { id: "t1" } as ThreadSummary;

beforeEach(() => vi.clearAllMocks());

it.each<[Action, string, Action]>([
  ["archive", "Archived", "move_to_inbox"],
  ["trash", "Moved to bin", "undo_trash"],
])("offers Undo after %s", async (action, text, back) => {
  await act(thread, action);
  expect(toast).toHaveBeenCalledWith(text, "success", { undo: expect.any(Function) });
  await (vi.mocked(toast).mock.calls[0][2] as { undo: () => Promise<void> }).undo();
  expect(mail.act).toHaveBeenLastCalledWith(thread, back);
  expect(mail.refresh).toHaveBeenCalled();
});

it("says nothing when the action failed or leaves the conversation in reach", async () => {
  await act(thread, "star");
  mail.act.mockResolvedValueOnce(false);
  await act(thread, "trash");
  expect(toast).not.toHaveBeenCalled();
});
