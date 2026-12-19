import { describe, expect, it } from "vitest";
import { Island, enqueue, renderIsland } from "./island";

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
