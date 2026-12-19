import indexHtml from "../index.html?raw";
import { beforeEach, describe, expect, it } from "vitest";
import { setLang } from "./i18n";
import { applyChatColors, applyFit, applyParts, renderObs, renderOrca, renderSystem } from "./render";

function bar(): HTMLElement {
  document.body.innerHTML = indexHtml.slice(indexHtml.indexOf("<body>") + 6, indexHtml.indexOf("</body>"));
  return document.getElementById("widgets")!;
}

function chip(state: "waiting" | "working" | "done") {
  return { source: "orca" as const, id: state, title: state, state, updatedAtMs: Date.now(), kind: "chat" as const, repo: "", workspace: "", lastMessage: "", canReply: true, failed: false };
}

describe("applyParts", () => {
  beforeEach(() => setLang("pt"));

  it("hides the Screen word and keeps the icon", () => {
    const root = bar();
    applyParts(root, { "screen.word": false });
    expect(root.querySelector("#online-word")!.hasAttribute("data-part-off")).toBe(true);
    expect(root.querySelector("#screen-icon")!.hasAttribute("data-part-off")).toBe(false);
  });

  it("shows the CPU icon only when asked", () => {
    const root = bar();
    applyParts(root, {});
    expect(root.querySelector("#cpu-meter .icon")!.hasAttribute("data-part-off")).toBe(true);
    applyParts(root, { "cpu.icon": true });
    expect(root.querySelector("#cpu-meter .icon")!.hasAttribute("data-part-off")).toBe(false);
  });

  it("hides RAM alone", () => {
    const root = bar();
    applyParts(root, { ram: false });
    expect(root.querySelector("#ram-meter")!.hasAttribute("data-part-off")).toBe(true);
    expect(root.querySelector("#cpu-meter")!.hasAttribute("data-part-off")).toBe(false);
  });

  it("marks the network without units", () => {
    const root = bar();
    applyParts(root, { "net.unit": false });
    expect(root.querySelector("#net")!.hasAttribute("data-no-unit")).toBe(true);
  });

  it("tags every piece id once at least", () => {
    const root = bar();
    const ids = new Set(Array.from(root.querySelectorAll("[data-part]")).map((el) => el.getAttribute("data-part")));
    for (const id of ["screen.icon", "screen.word", "cpu", "cpu.word", "cpu.icon", "ram", "ram.word", "ram.icon", "gpu.word", "gpu.icon", "net.arrows", "net.down", "net.up", "media.note", "media.title", "media.buttons", "tray.count"])
      expect(ids.has(id)).toBe(true);
  });
});

describe("renderOrca with parts", () => {
  beforeEach(() => setLang("pt"));

  it("hides a counter that is off and fixes the leads", () => {
    const root = bar();
    const orca = root.querySelector<HTMLElement>("#orca")!;
    renderOrca(orca, [chip("working"), chip("done")], Date.now(), { "orca.working": false });
    expect(orca.querySelector<HTMLElement>("#orca-working")!.hidden).toBe(true);
    expect(orca.querySelector<HTMLElement>("#orca-done .lead")!.hidden).toBe(true);
  });

  it("writes only the number when the word is off", () => {
    const root = bar();
    const orca = root.querySelector<HTMLElement>("#orca")!;
    renderOrca(orca, [chip("working")], Date.now(), { "orca.working.word": false });
    expect(orca.querySelector("#orca-working .text")!.textContent).toBe("1");
  });
});

describe("chats with every visible counter off", () => {
  beforeEach(() => setLang("pt"));

  it("hides the whole item instead of an empty pill", () => {
    const root = bar();
    const orca = root.querySelector<HTMLElement>("#orca")!;
    renderOrca(orca, [chip("waiting")], Date.now(), { "orca.waiting": false });
    expect(orca.hidden).toBe(true);
    renderOrca(orca, [chip("waiting"), chip("done")], Date.now(), { "orca.waiting": false });
    expect(orca.hidden).toBe(false);
  });

  it("stays up while a notice is showing", () => {
    const root = bar();
    const orca = root.querySelector<HTMLElement>("#orca")!;
    root.querySelector<HTMLElement>("#island")!.hidden = false;
    renderOrca(orca, [chip("waiting")], Date.now(), { "orca.waiting": false });
    expect(orca.hidden).toBe(false);
  });
});

describe("network tooltip", () => {
  it("keeps the unit even when the bar hides it", () => {
    const root = bar();
    renderSystem(root, { cpuPercent: 1, ramUsedGb: 1, ramPercent: 3, gpuPercent: null, net: { downBps: 500 * 1024, upBps: 2 * 1024 * 1024 } }, { "net.unit": false });
    expect(root.querySelector<HTMLElement>("#net")!.title).toBe("↓ 500 KB/s ↑ 2,0 MB/s");
    expect(root.querySelector("#net-down")!.textContent).toBe("0,5");
  });
});

describe("renderObs with parts", () => {
  const live = { connected: true, recording: false, recordMs: 0, streaming: true, streamMs: 83_000 };

  it("drops the time", () => {
    const el = document.createElement("div");
    renderObs(el, live, { "obs.time": false });
    expect(el.textContent).toBe("LIVE");
  });

  it("drops the label", () => {
    const el = document.createElement("div");
    renderObs(el, live, { "obs.label": false });
    expect(el.textContent).toBe("1:23");
  });
});

describe("chat colors", () => {
  it("paints each counter and keeps padrão as today", () => {
    const root = bar();
    const orca = root.querySelector<HTMLElement>("#orca")!;
    applyChatColors(orca, { waiting: "padrao", working: "azul", done: "#123456" });
    expect(orca.style.getPropertyValue("--c-waiting")).toBe("");
    expect(orca.style.getPropertyValue("--c-working")).toBe("#4ea1ff");
    expect(orca.style.getPropertyValue("--c-done")).toBe("#123456");
    applyChatColors(orca, { waiting: "padrao", working: "padrao", done: "padrao" });
    expect(orca.style.getPropertyValue("--c-working")).toBe("");
  });
});

describe("polish", () => {
  beforeEach(() => setLang("pt"));

  it("dims a bare done count like compact mode did", () => {
    const root = bar();
    const orca = root.querySelector<HTMLElement>("#orca")!;
    renderOrca(orca, [chip("done")], Date.now(), { "orca.done.word": false });
    expect(orca.querySelector("#orca-done")!.hasAttribute("data-bare")).toBe(true);
    renderOrca(orca, [chip("done")], Date.now(), {});
    expect(orca.querySelector("#orca-done")!.hasAttribute("data-bare")).toBe(false);
  });

  it("drops separators around an item whose pieces are all off", () => {
    const root = bar();
    root.querySelector<HTMLElement>("#gpu-meter")!.hidden = false;
    applyParts(root, { cpu: false, ram: false });
    applyFit(root);
    const visible = Array.from(root.children).filter(
      (el) => !(el as HTMLElement).hidden && !el.hasAttribute("data-dropped") && !el.hasAttribute("data-off") && !el.hasAttribute("data-part-off"),
    );
    const pairs = visible.slice(1).filter((el, i) => el.classList.contains("sep") && visible[i].classList.contains("sep"));
    expect(pairs.length).toBe(0);
  });

  it("starts with the default-off icons hidden before settings arrive", () => {
    const root = bar();
    for (const id of ["cpu", "ram", "gpu"]) expect(root.querySelector(`#${id}-meter .icon`)!.hasAttribute("data-part-off")).toBe(true);
  });
});

describe("RAM as a percentage", () => {
  it("shows GB by default and percent when asked", () => {
    const root = bar();
    const stats = { cpuPercent: 10, ramUsedGb: 27, ramPercent: 42, gpuPercent: null, net: null };
    renderSystem(root, stats, {});
    expect(root.querySelector("#ram")!.textContent).toBe("27 GB");
    renderSystem(root, stats, { "ram.percent": true });
    expect(root.querySelector("#ram")!.textContent).toBe("42%");
    expect(root.querySelector<HTMLElement>("#ram-meter")!.title).toBe("RAM 27 GB (42%)");
  });
});
