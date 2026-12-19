import { afterEach, describe, expect, it } from "vitest";
import { setLang } from "./i18n";
import { Chip, ChipState, OVERDUE_MS, Show, ago, applyOrder, applyShow, chipTitle, formatClock, formatMemory, formatOnline, formatRate, indicator, moveItem, orcaTexts, panelSections, rowTime, truncate } from "./render";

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
    applyShow(root, { chats: true, orca: false, t3: false, screen: true, system: true, gpu: true, network: true, media: true, mic: true, obs: true, tray: true, vibrance: true, ...show });
    return off.get("#orca");
  }

  it("keeps the counter while either source is on", () => {
    expect(orcaOff({ t3: true })).toBe(false);
    expect(orcaOff({ orca: true })).toBe(false);
    expect(orcaOff({})).toBe(true);
  });

  it("hides the counter when chats are off", () => {
    expect(orcaOff({ orca: true, chats: false })).toBe(true);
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

describe("formatRate", () => {
  it("formats with the unit", () => {
    expect(formatRate(0, true)).toBe("0 KB/s");
    expect(formatRate(120 * 1024, true)).toBe("120 KB/s");
    expect(formatRate(2.4 * 1024 * 1024, true)).toBe("2,4 MB/s");
    expect(formatRate(12.6 * 1024 * 1024, true)).toBe("13 MB/s");
    expect(formatRate(5 * 1024 * 1024, true)).toBe("5,0 MB/s");
  });
  it("formats without the unit", () => {
    expect(formatRate(0, false)).toBe("0,0");
    expect(formatRate(120 * 1024, false)).toBe("0,1");
    expect(formatRate(12 * 1024 * 1024, false)).toBe("12,0");
    expect(formatRate(5 * 1024 * 1024, false)).toBe("5,0");
  });
});

describe("orcaTexts", () => {
  const ind = { waiting: 1, working: 7, done: 2, overdue: false };
  it("words when full", () => expect(orcaTexts(ind, { waiting: true, working: true, done: true })).toEqual({ waiting: "1 esperando você", working: "7 rodando", done: "2 terminaram" }));
  it("drops only the words turned off", () =>
    expect(orcaTexts(ind, { waiting: true, working: false, done: true })).toEqual({ waiting: "1 esperando você", working: "7", done: "2 terminaram" }));
});

describe("applyOrder", () => {
  it("reorders widgets with one separator between", () => {
    document.body.innerHTML = `<div id="w"><div id="orca"></div><span class="sep"></span><div id="screen"></div><span class="sep"></span><div id="cpu-meter"></div><div id="ram-meter"></div><span class="sep"></span><div id="gpu-meter"></div><span class="sep"></span><div id="net"></div><span class="sep"></span><div id="media"></div></div>`;
    const root = document.getElementById("w")!;
    applyOrder(root, ["media", "system", "orca", "screen", "gpu", "network"]);
    const ids = Array.from(root.children).map((el) => el.id || "|");
    expect(ids).toEqual(["media", "|", "cpu-meter", "ram-meter", "|", "orca", "|", "screen", "|", "gpu-meter", "|", "net"]);
  });

  it("keeps the update button first", () => {
    document.body.innerHTML = `<div id="w"><button id="update"></button><div id="orca"></div><span class="sep"></span><div id="screen"></div><span class="sep"></span><div id="cpu-meter"></div><div id="ram-meter"></div><span class="sep"></span><div id="gpu-meter"></div><span class="sep"></span><div id="net"></div><span class="sep"></span><div id="media"></div></div>`;
    const root = document.getElementById("w")!;
    applyOrder(root, ["media", "system", "orca", "screen", "gpu", "network"]);
    expect(root.firstElementChild!.id).toBe("update");
    expect(root.children[1].id).toBe("media");
  });
});

describe("moveItem", () => {
  it("moves down and up without mutating", () => {
    const list = ["a", "b", "c", "d"];
    expect(moveItem(list, 0, 2)).toEqual(["b", "c", "a", "d"]);
    expect(moveItem(list, 3, 0)).toEqual(["d", "a", "b", "c"]);
    expect(moveItem(list, 1, 1)).toEqual(list);
    expect(list).toEqual(["a", "b", "c", "d"]);
  });
});

describe("English", () => {
  afterEach(() => {
    setLang("pt");
  });

  it("times", () => {
    setLang("en");
    expect(ago(59_000, 0)).toBe("now");
    expect(ago(60 * 60_000, 0)).toBe("1 h");
    expect(rowTime(chip("waiting", NOW - 30_000), NOW)).toBe("now");
    expect(rowTime(chip("waiting", NOW - 12 * 60_000), NOW)).toBe("waiting 12 min");
    expect(rowTime(chip("working", NOW - 12 * 60_000), NOW)).toBe("12 min");
    expect(rowTime({ ...chip("done", NOW), failed: true }, NOW)).toBe("failed just now");
    expect(rowTime({ ...chip("done", NOW - 5 * 60_000), failed: true }, NOW)).toBe("failed 5 min ago");
  });

  it("counters", () => {
    setLang("en");
    expect(orcaTexts({ waiting: 1, working: 7, done: 2, overdue: false }, { waiting: true, working: true, done: true })).toEqual({ waiting: "1 waiting for you", working: "7 running", done: "2 finished" });
    expect(orcaTexts({ waiting: 0, working: 0, done: 1, overdue: false }, { waiting: true, working: true, done: true }).done).toBe("1 finished");
  });

  it("sections and numbers", () => {
    setLang("en");
    expect(panelSections([chip("waiting", NOW), chip("working", NOW), chip("done", NOW)]).map((s) => s.title)).toEqual(["Waiting for you", "Running", "Finished"]);
    expect(formatMemory(1536)).toBe("1.5 GB");
    expect(formatRate(1.5 * 1024 * 1024, true)).toBe("1.5 MB/s");
    expect(formatRate(1.5 * 1024 * 1024, false)).toBe("1.5");
    expect(formatOnline(1234)).toBe("1,234");
  });
});

describe("chipTitle", () => {
  afterEach(() => {
    setLang("pt");
  });

  it("names untitled chats in the current language", () => {
    expect(chipTitle({ ...chip("working", NOW), title: "  " })).toBe("Sem título");
    setLang("en");
    expect(chipTitle({ ...chip("working", NOW), title: "" })).toBe("Untitled");
    expect(chipTitle({ ...chip("working", NOW), title: " Loja " })).toBe("Loja");
  });
});
