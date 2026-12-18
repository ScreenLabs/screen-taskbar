import { describe, expect, it } from "vitest";
import { Chip, ChipState, OVERDUE_MS, ago, indicator, truncate } from "./render";

function chip(state: ChipState, updatedAtMs: number, id = `${state}-${updatedAtMs}`): Chip {
  return {
    id,
    title: id,
    state,
    updatedAtMs,
    kind: "chat",
    repo: "",
    workspace: "",
    lastMessage: "",
    canReply: false,
  };
}

const NOW = 1_800_000_000_000;

describe("indicator", () => {
  it("counts states", () => {
    const chips = [
      chip("waiting", NOW, "a"),
      chip("waiting", NOW, "b"),
      chip("working", NOW, "c"),
      chip("working", NOW, "d"),
      chip("working", NOW, "e"),
      chip("done", NOW, "f"),
    ];
    expect(indicator(chips, NOW)).toEqual({ waiting: 2, working: 3, done: 1, overdue: false });
  });

  it("is overdue at ten minutes", () => {
    expect(OVERDUE_MS).toBe(600_000);
    expect(indicator([chip("waiting", NOW - 600_000)], NOW).overdue).toBe(true);
    expect(indicator([chip("waiting", NOW - 599_999)], NOW).overdue).toBe(false);
    expect(indicator([chip("working", NOW - 9_999_999)], NOW).overdue).toBe(false);
  });
});

describe("ago", () => {
  it("labels", () => {
    expect(ago(59_000, 0)).toBe("agora");
    expect(ago(120_000, 0)).toBe("2 min");
    expect(ago(7_200_000, 0)).toBe("2 h");
  });
});

describe("truncate", () => {
  it("keeps emoji whole", () => {
    const out = truncate("😀".repeat(30), 18);
    expect(Array.from(out).length).toBe(18);
    expect(out.endsWith("…")).toBe(true);
  });
});
