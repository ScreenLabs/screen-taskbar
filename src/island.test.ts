import { describe, expect, it, vi } from "vitest";
import { Island, enqueue, islandPlayer, islandSlot, renderIsland } from "./island";

const done = (title: string): Island => ({ kind: "done", title, body: "" });

describe("enqueue", () => {
  it("queues in arrival order", () => {
    expect(enqueue(enqueue([], done("A")), done("B")).map((i) => i.title)).toEqual(["A", "B"]);
  });

  it("collapses a long queue", () => {
    const q = [done("A"), done("B"), done("C")].reduce(enqueue, [] as Island[]);
    const next = enqueue(q, done("D"));
    expect(next).toEqual([{ kind: "many", title: "4 avisos", body: "A, B, C, D" }]);
    expect(enqueue(next, done("E"))).toEqual([{ kind: "many", title: "5 avisos", body: "A, B, C, D, E" }]);
  });
});

describe("renderIsland", () => {
  it("renders kind, title and body", () => {
    const el = document.createElement("div");
    el.innerHTML = '<span class="island-dot"></span><b class="island-title"></b><span class="island-body"></span>';
    renderIsland(el, { kind: "live", title: "Você está ao vivo", body: "A live começou no OBS." });
    expect(el.dataset.kind).toBe("live");
    expect(el.querySelector(".island-title")!.textContent).toBe("Você está ao vivo");
    expect(el.querySelector<HTMLElement>(".island-body")!.hidden).toBe(false);
    renderIsland(el, done("X"));
    expect(el.querySelector<HTMLElement>(".island-body")!.hidden).toBe(true);
  });
});

describe("islandPlayer", () => {
  it("collapses four notices that arrive together into one island", () => {
    vi.useFakeTimers();
    const el = document.createElement("div");
    el.innerHTML = '<span class="island-dot"></span><b class="island-title"></b><span class="island-body"></span>';
    const player = islandPlayer(el, () => {});
    ["A", "B", "C", "D"].forEach((title) => player.push(done(title)));
    expect(el.querySelector(".island-title")!.textContent).toBe("4 avisos");
    vi.advanceTimersByTime(10000);
    expect(el.hidden).toBe(true);
    vi.useRealTimers();
  });
});

describe("islandSlot", () => {
  it("shows chat notices in the chats pill and flashes the widget for the rest", () => {
    expect(["waiting", "done", "failed", "many"].map((kind) => islandSlot(kind as Island["kind"]))).toEqual(["chats", "chats", "chats", "chats"]);
    expect(islandSlot("live")).toBe("obs");
    expect(islandSlot("rec")).toBe("obs");
    expect(islandSlot("update")).toBe("update");
  });
});
