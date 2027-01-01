import { describe, expect, it } from "vitest";
import { fileSize, linkify, senderLine, shortDate } from "./format";
import { leavesView } from "./listing";

describe("format", () => {
  it("shortens dates by how far back they are", () => {
    const now = new Date(2026, 11, 10, 15, 0);
    expect(shortDate(new Date(2026, 11, 10, 9, 5).getTime(), now)).toMatch(/9[:.]05/);
    expect(shortDate(new Date(2026, 2, 4).getTime(), now)).not.toMatch(/2026/);
    expect(shortDate(new Date(2024, 2, 4).getTime(), now)).toMatch(/2024/);
  });

  it("sizes files and lists senders", () => {
    expect(fileSize(512)).toBe("512 B");
    expect(fileSize(48_213)).toBe("47 KB");
    expect(fileSize(1_204_000)).toBe("1.1 MB");
    expect(senderLine([])).toBe("Unknown sender");
    expect(senderLine(["A", "B", "C", "D"])).toBe("A, B and 2 more");
  });

  it("finds web links in text and leaves the full stop out", () => {
    expect(linkify("See https://a.example/x?y=1. Thanks")).toEqual([
      { text: "See " },
      { text: "https://a.example/x?y=1", href: "https://a.example/x?y=1" },
      { text: ". Thanks" },
    ]);
    expect(linkify("javascript:alert(1) file:///c:/x")).toEqual([
      { text: "javascript:alert(1) file:///c:/x" },
    ]);
  });
});

describe("leavesView", () => {
  it("knows which actions take a conversation out of the list", () => {
    const inbox = { account: null, label: "INBOX", query: null };
    const bin = { account: null, label: "TRASH", query: null };
    expect(leavesView(inbox, "archive")).toBe(true);
    expect(leavesView(inbox, "mark_read")).toBe(false);
    expect(leavesView(bin, "trash")).toBe(false);
    expect(leavesView(bin, "restore")).toBe(true);
    expect(leavesView({ account: null, label: "SPAM", query: null }, "move_to_inbox")).toBe(true);
    expect(leavesView({ account: null, label: "STARRED", query: null }, "unstar")).toBe(true);
  });
});
