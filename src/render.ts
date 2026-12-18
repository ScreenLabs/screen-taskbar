export type ChipState = "waiting" | "working" | "done";

export interface Chip {
  id: string;
  title: string;
  state: ChipState;
  updatedAtMs: number;
}

export interface ScreenStatus {
  online: number | null;
  stale: boolean;
  favicon: string | null;
}

export interface SystemStats {
  cpuPercent: number;
  ramUsedGb: number;
}

export interface OrcaSummary {
  pill: Chip | null;
  waiting: number;
  working: number;
  done: number;
}

const numberFormat = new Intl.NumberFormat("pt-BR");

const stateLabel: Record<ChipState, string> = {
  waiting: "esperando você",
  working: "rodando",
  done: "terminou",
};

export function formatOnline(n: number | null): string {
  return n === null ? "—" : numberFormat.format(n);
}

export function truncate(title: string, max = 18): string {
  const chars = Array.from(title);
  return chars.length <= max ? title : chars.slice(0, max - 1).join("") + "…";
}

export function orcaSummary(chips: Chip[]): OrcaSummary {
  const waiting = chips.filter((c) => c.state === "waiting").sort((a, b) => b.updatedAtMs - a.updatedAtMs);
  return {
    pill: waiting[0] ?? null,
    waiting: Math.max(waiting.length - 1, 0),
    working: chips.filter((c) => c.state === "working").length,
    done: chips.filter((c) => c.state === "done").length,
  };
}

function setText(el: Element, text: string) {
  if (el.textContent !== text) el.textContent = text;
}

function setCount(el: HTMLElement, n: number) {
  el.hidden = n === 0;
  setText(el.querySelector(".num")!, String(n));
}

export function renderOrca(root: HTMLElement, chips: Chip[]) {
  const summary = orcaSummary(chips);
  const pill = root.querySelector<HTMLElement>("#pill")!;
  pill.hidden = summary.pill === null;
  if (summary.pill) setText(pill.querySelector(".name")!, truncate(summary.pill.title));
  const waitingEl = root.querySelector<HTMLElement>("#count-waiting")!;
  waitingEl.dataset.rest = String(summary.waiting);
  waitingEl.dataset.total = String(summary.waiting + (summary.pill ? 1 : 0));
  setCount(waitingEl, summary.waiting);
  setCount(root.querySelector("#count-working")!, summary.working);
  setCount(root.querySelector("#count-done")!, summary.done);
  root.hidden = chips.length === 0;
  root.title = chips.map((c) => `${c.title} — ${stateLabel[c.state]}`).join("\n");
}

export function renderScreen(root: HTMLElement, status: ScreenStatus) {
  root.classList.toggle("stale", status.stale);
  const icon = root.querySelector<HTMLImageElement>("#screen-icon")!;
  if (status.favicon && icon.getAttribute("src") !== status.favicon) icon.src = status.favicon;
  setText(root.querySelector("#screen-online")!, formatOnline(status.online));
}

export function renderSystem(root: HTMLElement, stats: SystemStats) {
  setText(root.querySelector("#cpu")!, `${stats.cpuPercent}%`);
  setText(root.querySelector("#ram")!, `${stats.ramUsedGb} GB`);
}

const dropOrder = ["#pill", "#online-word", "#ram-meter", "#cpu-meter"];

function showWaitingTotal(root: HTMLElement, total: boolean) {
  const waitingEl = root.querySelector<HTMLElement>("#count-waiting");
  if (!waitingEl) return;
  setCount(waitingEl, Number((total ? waitingEl.dataset.total : waitingEl.dataset.rest) ?? 0));
}

export function applyFit(root: HTMLElement) {
  root.querySelectorAll<HTMLElement>("[data-dropped]").forEach((el) => {
    el.removeAttribute("data-dropped");
  });
  showWaitingTotal(root, false);
  for (const selector of dropOrder) {
    if (root.scrollWidth <= root.clientWidth) return;
    root.querySelector<HTMLElement>(selector)?.setAttribute("data-dropped", "");
    if (selector === "#pill") showWaitingTotal(root, true);
  }
}
