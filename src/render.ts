export type ChipState = "waiting" | "working" | "done";

export type AgentKind = "chat" | "terminal";

export type Source = "orca" | "t3";

export const sourceNames: Record<Source, string> = { orca: "Orca", t3: "T3" };

export interface Chip {
  source: Source;
  id: string;
  title: string;
  state: ChipState;
  updatedAtMs: number;
  kind: AgentKind;
  repo: string;
  workspace: string;
  lastMessage: string;
  canReply: boolean;
  failed: boolean;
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

export const OVERDUE_MS = 600_000;

export interface Indicator {
  waiting: number;
  working: number;
  done: number;
  overdue: boolean;
}

const numberFormat = new Intl.NumberFormat("pt-BR");

export interface MediaInfo {
  title: string;
  artist: string;
  label: string;
  playing: boolean;
}

export function renderMedia(root: HTMLElement, media: MediaInfo | null) {
  root.hidden = media === null;
  if (!media) return;
  const title = root.querySelector("#media-title")!;
  setText(title, media.label);
  root.title = media.label;
  root.classList.toggle("playing", media.playing);
}

export interface MediaDetails {
  title: string;
  artist: string;
  album: string;
  app: string;
  playing: boolean;
  positionMs: number;
  durationMs: number;
  artKey: string;
  volume: number | null;
}

export function formatClock(ms: number): string {
  const total = Math.floor(Math.max(ms, 0) / 1000);
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = String(total % 60).padStart(2, "0");
  return hours > 0 ? `${hours}:${String(minutes).padStart(2, "0")}:${seconds}` : `${minutes}:${seconds}`;
}

export interface ProcRow {
  name: string;
  count: number;
  cpuPercent: number;
  memoryMb: number;
}

export interface TopProcesses {
  cpu: ProcRow[];
  memory: ProcRow[];
}

const gbFormat = new Intl.NumberFormat("pt-BR", { minimumFractionDigits: 1, maximumFractionDigits: 1 });

export function formatMemory(mb: number): string {
  return mb < 1024 ? `${mb} MB` : `${gbFormat.format(mb / 1024)} GB`;
}

export function formatOnline(n: number | null): string {
  return n === null ? "—" : numberFormat.format(n);
}

export function truncate(title: string, max = 18): string {
  const chars = Array.from(title);
  return chars.length <= max ? title : chars.slice(0, max - 1).join("") + "…";
}

export function indicator(chips: Chip[], nowMs: number): Indicator {
  const waiting = chips.filter((c) => c.state === "waiting");
  return {
    waiting: waiting.length,
    working: chips.filter((c) => c.state === "working").length,
    done: chips.filter((c) => c.state === "done").length,
    overdue: waiting.some((c) => nowMs - c.updatedAtMs >= OVERDUE_MS),
  };
}

export function ago(nowMs: number, atMs: number): string {
  const minutes = Math.floor(Math.max(nowMs - atMs, 0) / 60_000);
  if (minutes < 1) return "agora";
  if (minutes < 60) return `${minutes} min`;
  return `${Math.floor(minutes / 60)} h`;
}

export interface PanelSection {
  title: string;
  chips: Chip[];
}

const sectionTitles: [ChipState, string][] = [
  ["waiting", "Esperando você"],
  ["working", "Rodando"],
  ["done", "Terminou"],
];

export function panelSections(chips: Chip[]): PanelSection[] {
  return sectionTitles
    .map(([state, title]) => ({
      title,
      chips: chips.filter((c) => c.state === state).sort((a, b) => b.updatedAtMs - a.updatedAtMs),
    }))
    .filter((section) => section.chips.length > 0);
}

export function rowTime(chip: Chip, nowMs: number): string {
  const label = ago(nowMs, chip.updatedAtMs);
  if (chip.failed) return label === "agora" ? "falhou agora" : `falhou há ${label}`;
  return chip.state === "waiting" && label !== "agora" ? `esperando há ${label}` : label;
}

function setText(el: Element, text: string) {
  if (el.textContent !== text) el.textContent = text;
}

function setPart(root: HTMLElement, selector: string, count: number, text: string) {
  const el = root.querySelector<HTMLElement>(selector)!;
  el.hidden = count === 0;
  setText(el.querySelector(".text")!, text);
}

export function renderOrca(root: HTMLElement, chips: Chip[], nowMs: number) {
  const ind = indicator(chips, nowMs);
  setPart(root, "#orca-waiting", ind.waiting, `${ind.waiting} esperando você`);
  setPart(root, "#orca-working", ind.working, `${ind.working} rodando`);
  setPart(root, "#orca-done", ind.done, ind.done === 1 ? "1 terminou" : `${ind.done} terminaram`);
  root.querySelector("#orca-waiting")!.classList.toggle("overdue", ind.overdue);
  root.hidden = chips.length === 0;
  updateLeads(root);
}

function shown(el: Element): boolean {
  return !(el as HTMLElement).hidden && !el.hasAttribute("data-dropped") && !el.hasAttribute("data-off");
}

export interface Show {
  orca: boolean;
  t3: boolean;
  screen: boolean;
  system: boolean;
  media: boolean;
}

const showGroups: [(keyof Show)[], string[]][] = [
  [["orca", "t3"], ["#orca"]],
  [["screen"], ["#screen"]],
  [["system"], ["#cpu-meter", "#ram-meter"]],
  [["media"], ["#media"]],
];

export function applyShow(root: HTMLElement, show: Show) {
  for (const [keys, selectors] of showGroups)
    for (const selector of selectors) root.querySelector(selector)?.toggleAttribute("data-off", !keys.some((key) => show[key]));
}

function updateLeads(orca: HTMLElement) {
  const parts = Array.from(orca.querySelectorAll<HTMLElement>(".part")).filter(shown);
  parts.forEach((part, i) => {
    const lead = part.querySelector<HTMLElement>(".lead");
    if (lead) lead.hidden = i === 0;
  });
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

const dropOrder = ["#orca-done", "#media-title", "#online-word", "#orca-working", "#media", "#ram-meter", "#cpu-meter"];

function lastVisiblePart(el: HTMLElement): boolean {
  const pill = el.closest("#orca-pill");
  if (!pill || !el.classList.contains("part")) return false;
  return Array.from(pill.querySelectorAll(".part")).filter(shown).length <= 1;
}

function tidySeparators(root: HTMLElement) {
  let previous: Element | null = null;
  for (const el of Array.from(root.children)) {
    if (!el.classList.contains("sep")) {
      if (shown(el)) previous = el;
      continue;
    }
    el.removeAttribute("data-dropped");
    const next = nextShown(el);
    if (!previous || previous.classList.contains("sep") || !next || next.classList.contains("sep")) {
      el.setAttribute("data-dropped", "");
    } else {
      previous = el;
    }
  }
}

function nextShown(el: Element): Element | null {
  let next = el.nextElementSibling;
  while (next && !shown(next)) next = next.nextElementSibling;
  return next;
}

function overflowing(root: HTMLElement): boolean {
  return root.scrollWidth > root.clientWidth;
}

export function applyFit(root: HTMLElement) {
  root.querySelectorAll<HTMLElement>("[data-dropped]").forEach((el) => el.removeAttribute("data-dropped"));
  const orca = root.querySelector<HTMLElement>("#orca");
  tidySeparators(root);
  for (const selector of dropOrder) {
    if (!overflowing(root)) break;
    const el = root.querySelector<HTMLElement>(selector);
    if (!el || !shown(el) || lastVisiblePart(el)) continue;
    el.setAttribute("data-dropped", "");
    if (orca) updateLeads(orca);
    tidySeparators(root);
  }
  if (orca) updateLeads(orca);
}
