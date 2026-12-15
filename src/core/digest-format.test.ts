import { describe, expect, it } from "vitest";
import { ago, cost, daysUntil, deadlineText, every } from "./digest-format";

const now = new Date(2026, 11, 15, 23, 30);

describe("deadlines", () => {
  it("counts whole local days, whatever the time of day", () => {
    expect(daysUntil("2026-12-15", now)).toBe(0);
    expect(daysUntil("2026-12-16", now)).toBe(1);
    expect(daysUntil("2027-01-01", now)).toBe(17);
    expect(daysUntil("2026-12-10", now)).toBe(-5);
  });
  it("says how far a deadline is", () => {
    expect(deadlineText("2026-12-15", now)).toBe("Today");
    expect(deadlineText("2026-12-16", now)).toBe("Tomorrow");
    expect(deadlineText("2026-12-20", now)).toBe("In 5 days");
    expect(deadlineText("2026-12-14", now)).toBe("Passed");
  });
});

describe("small phrases", () => {
  it("says how long ago", () => {
    const t = now.getTime();
    expect(ago(t - 20_000, t)).toBe("just now");
    expect(ago(t - 5 * 60_000, t)).toBe("5 min ago");
    expect(ago(t - 3 * 3_600_000, t)).toBe("3 h ago");
    expect(ago(t - 26 * 3_600_000, t)).toBe("yesterday");
    expect(ago(t - 72 * 3_600_000, t)).toBe("3 days ago");
  });
  it("names intervals and costs", () => {
    expect(every(30)).toBe("Every 30 min");
    expect(every(60)).toBe("Hourly");
    expect(every(180)).toBe("Every 3 h");
    expect(every(1440)).toBe("Daily");
    expect(every(90)).toBe("Every 90 min");
    expect(cost(0.211, false)).toBe("About $0.21");
    expect(cost(0.001, false)).toBe("Under $0.01");
    expect(cost(0.4, true)).toBe("Cost unknown");
  });
});
