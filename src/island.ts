export type IslandKind = "waiting" | "done" | "failed" | "live" | "rec" | "update" | "many";

export interface Island {
  kind: IslandKind;
  title: string;
  body: string;
}

export const ISLAND_HOLD_MS = 4000;
const MAX_QUEUE = 3;

export function enqueue(queue: Island[], incoming: Island): Island[] {
  const next = [...queue, incoming];
  if (next.length <= MAX_QUEUE && !queue.some((island) => island.kind === "many")) return next;
  const titles = next.flatMap((island) => (island.kind === "many" ? island.body.split(", ") : [island.title]));
  return [{ kind: "many", title: `${titles.length} avisos`, body: titles.join(", ") }];
}

export function islandSlot(kind: IslandKind): "chats" | "obs" | "update" {
  if (kind === "live" || kind === "rec") return "obs";
  if (kind === "update") return "update";
  return "chats";
}

export function renderIsland(el: HTMLElement, island: Island) {
  el.dataset.kind = island.kind;
  el.querySelector(".island-title")!.textContent = island.title;
  const body = el.querySelector<HTMLElement>(".island-body")!;
  body.textContent = island.body;
  body.hidden = island.body === "";
}

export interface IslandPlayer {
  push(island: Island): void;
  hold(island: Island | null): void;
}

export function islandPlayer(el: HTMLElement, act: (island: Island) => void): IslandPlayer {
  let queue: Island[] = [];
  let current: Island | null = null;
  let held = false;
  let timer: number | undefined;
  let closing: number | undefined;

  const open = (island: Island) => {
    window.clearTimeout(closing);
    renderIsland(el, island);
    el.hidden = false;
    requestAnimationFrame(() => el.classList.add("open"));
  };

  const close = () => {
    window.clearTimeout(timer);
    el.classList.remove("open");
    closing = window.setTimeout(() => {
      el.hidden = true;
      current = null;
      play();
    }, 400);
  };

  const wait = () => {
    window.clearTimeout(timer);
    timer = window.setTimeout(close, ISLAND_HOLD_MS);
  };

  const play = () => {
    if (held || current || queue.length === 0) return;
    current = queue[0];
    queue = queue.slice(1);
    open(current);
    wait();
  };

  el.addEventListener("mouseenter", () => window.clearTimeout(timer));
  el.addEventListener("mouseleave", () => {
    if (current && !held) wait();
  });
  el.addEventListener("click", (event) => {
    event.stopPropagation();
    if (!current || held) return;
    const island = current;
    close();
    act(island);
  });
  el.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    event.stopPropagation();
    if (current && !held) close();
  });

  return {
    push(island) {
      if (!current) {
        queue = enqueue(queue, island);
        play();
        return;
      }
      const merged = enqueue([current, ...queue], island);
      queue = merged.slice(1);
      if (merged[0] === current) return;
      current = merged[0];
      if (held) return;
      open(current);
      wait();
    },
    hold(island) {
      if (island) {
        if (held) return;
        held = true;
        window.clearTimeout(timer);
        open(island);
        return;
      }
      if (!held) return;
      held = false;
      if (current) {
        open(current);
        wait();
      } else close();
    },
  };
}
