import { expect, it, vi } from "vitest";

vi.mock("./api", () => ({ api: { setUnsaved: vi.fn(async () => {}) } }));

import { api } from "./api";
import { hold } from "./unsaved";

it("tells the shell once when the first text is held and once when the last is let go", async () => {
  const calls = () => vi.mocked(api.setUnsaved).mock.calls.map(([on]) => on);
  const first = hold();
  const second = hold();
  await vi.waitFor(() => expect(calls()).toEqual([true]));
  first();
  await Promise.resolve();
  expect(calls()).toEqual([true]);
  second();
  await vi.waitFor(() => expect(calls()).toEqual([true, false]));
});
