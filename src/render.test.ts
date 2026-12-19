import { describe, expect, it } from "vitest";
import { Chip, ChipState, Show, applyShow, OVERDUE_MS, ago, formatClock, formatMemory, indicator, panelSections, rowTime, truncate } from "./render";

function chip(state: ChipState, updatedAtMs: number, id = `${state}-${updatedAtMs}`): Chip {
  return {
    source: "t3",
    id,
    title: id,
    state,
    updatedAtMs,
    kind: "chat",
    repo: "",
    workspace: "",
    lastMessage: "",
    canReply: false,
    failed: false,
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

describe("panelSections", () => {
  it("orders and skips empty", () => {
    const sections = panelSections([
      chip("done", 5, "d"),
      chip("waiting", 1, "w-old"),
      chip("waiting", 9, "w-new"),
    ]);
    expect(sections.map((s) => s.title)).toEqual(["Esperando você", "Terminou"]);
    expect(sections[0].chips.map((c) => c.id)).toEqual(["w-new", "w-old"]);
  });
});

describe("rowTime", () => {
  it("says how long a chat waits", () => {
    expect(rowTime(chip("waiting", NOW - 30_000), NOW)).toBe("agora");
    expect(rowTime(chip("waiting", NOW - 12 * 60_000), NOW)).toBe("esperando há 12 min");
    expect(rowTime(chip("working", NOW - 2 * 60_000), NOW)).toBe("2 min");
  });

  it("marks failed threads", () => {
    expect(rowTime({ ...chip("done", NOW), failed: true }, NOW)).toBe("falhou agora");
    expect(rowTime({ ...chip("done", NOW - 5 * 60_000), failed: true }, NOW)).toBe("falhou há 5 min");
  });
});

describe("applyShow", () => {
  function orcaOff(show: Partial<Show>): boolean | undefined {
    const off = new Map<string, boolean>();
    const root = {
      querySelector: (selector: string) => ({ toggleAttribute: (_: string, on: boolean) => off.set(selector, on) }),
    } as unknown as HTMLElement;
    applyShow(root, { orca: false, t3: false, screen: true, system: true, media: true, ...show });
    return off.get("#orca");
  }

  it("keeps the counter while either source is on", () => {
    expect(orcaOff({ t3: true })).toBe(false);
    expect(orcaOff({ orca: true })).toBe(false);
    expect(orcaOff({})).toBe(true);
  });
});

describe("formatMemory", () => {
  it("uses MB below a gigabyte and pt-BR GB above", () => {
    expect(formatMemory(512)).toBe("512 MB");
    expect(formatMemory(1843)).toBe("1,8 GB");
  });
});

describe("formatClock", () => {
  it("shows m:ss and h:mm:ss", () => {
    expect(formatClock(185_000)).toBe("3:05");
    expect(formatClock(3_725_000)).toBe("1:02:05");
    expect(formatClock(0)).toBe("0:00");
  });
});
