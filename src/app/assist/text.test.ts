import { describe, expect, it } from "vitest";
import type { ChangeEntry } from "../../core/assist-types";
import { fieldRows, groups } from "./text";

const entry = (id: number, request: number | null): ChangeEntry => ({
  id,
  request,
  at: "2026-12-22T10:00:00Z",
  origin: "owner",
  label: "",
  target: { kind: "settings", id: "" },
  what: "",
  before: null,
  after: null,
  undoes: null,
  undoneBy: null,
  erased: false,
});

describe("fieldRows", () => {
  it("lists only what differs, looking into collection options", () => {
    const source = (enabled: boolean, target: string) =>
      JSON.stringify({ name: "A", enabled, config: { target } });
    expect(fieldRows(source(true, "x"), source(false, "x"))).toEqual([
      { field: "Switched on", before: "Yes", after: "No" },
    ]);
    expect(fieldRows(source(true, "x"), source(true, "y"))).toEqual([
      { field: "Address", before: "x", after: "y" },
    ]);
  });

  it("shows what was there when one side did not exist", () => {
    expect(fieldRows(null, JSON.stringify({ condition: "alone", query: null }))).toEqual([
      { field: "Condition", before: "Not there", after: "alone" },
    ]);
  });

  it("leaves plain text to be shown as it is", () => {
    expect(fieldRows("I like maps", "I like maps and trains")).toBeNull();
  });
});

describe("groups", () => {
  it("keeps neighbours of one request together and never joins changes without one", () => {
    const found = groups([entry(5, 2), entry(4, 2), entry(3, null), entry(2, null), entry(1, 2)]);
    expect(found.map((g) => g.entries.map((e) => e.id))).toEqual([[5, 4], [3], [2], [1]]);
  });
});
