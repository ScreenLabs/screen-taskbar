import { type PartId, type Parts, partOn } from "./parts";
import { Lang, formatNumber, texts } from "./i18n";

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

export interface NetRate {
  downBps: number;
  upBps: number;
}

export interface SystemStats {
  cpuPercent: number;
  ramUsedGb: number;
  ramPercent: number;
  gpuPercent: number | null;
  net: NetRate | null;
}

const KB = 1024;
const MB = 1024 * 1024;
export function formatRate(bps: number, unit: boolean): string {
  const mb = bps / MB;
  if (!unit) return formatNumber(mb, 1);
  if (bps < MB) return `${Math.round(bps / KB)} KB/s`;
  return mb < 10 ? `${formatNumber(mb, 1)} MB/s` : `${Math.round(mb)} MB/s`;
}

export const OVERDUE_MS = 600_000;

export interface Indicator {
  waiting: number;
  working: number;
  done: number;
  overdue: boolean;
}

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

export function formatMemory(mb: number): string {
  return mb < 1024 ? `${mb} MB` : `${formatNumber(mb / 1024, 1)} GB`;
}

export function formatOnline(n: number | null): string {
  return n === null ? "—" : formatNumber(n);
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

function minutesSince(nowMs: number, atMs: number): number {
  return Math.floor(Math.max(nowMs - atMs, 0) / 60_000);
}

export function ago(nowMs: number, atMs: number): string {
  const minutes = minutesSince(nowMs, atMs);
  if (minutes < 1) return texts().now;
  if (minutes < 60) return `${minutes} min`;
  return `${Math.floor(minutes / 60)} h`;
}

export interface PanelSection {
  title: string;
  chips: Chip[];
}

export function panelSections(chips: Chip[]): PanelSection[] {
  const titles: [ChipState, string][] = [
    ["waiting", texts().sectionWaiting],
    ["working", texts().sectionWorking],
    ["done", texts().sectionDone],
  ];
  return titles
    .map(([state, title]) => ({
      title,
      chips: chips.filter((c) => c.state === state).sort((a, b) => b.updatedAtMs - a.updatedAtMs),
    }))
    .filter((section) => section.chips.length > 0);
}

export function rowTime(chip: Chip, nowMs: number): string {
  const label = ago(nowMs, chip.updatedAtMs);
  const justNow = minutesSince(nowMs, chip.updatedAtMs) < 1;
  if (chip.failed) return justNow ? texts().failedNow : texts().failedAgo(label);
  return chip.state === "waiting" && !justNow ? texts().waitingFor(label) : label;
}

export function chipTitle(chip: Chip): string {
  return chip.title.trim() || texts().untitled;
}

function setText(el: Element, text: string) {
  if (el.textContent !== text) el.textContent = text;
}

function setPart(root: HTMLElement, selector: string, count: number, text: string) {
  const el = root.querySelector<HTMLElement>(selector)!;
  el.hidden = count === 0;
  setText(el.querySelector(".text")!, text);
}

export function orcaTexts(ind: Indicator, words: { waiting: boolean; working: boolean; done: boolean }): { waiting: string; working: string; done: string } {
  return {
    waiting: words.waiting ? texts().countWaiting(ind.waiting) : `${ind.waiting}`,
    working: words.working ? texts().countWorking(ind.working) : `${ind.working}`,
    done: words.done ? texts().countDone(ind.done) : `${ind.done}`,
  };
}

const ALL_WORDS = { waiting: true, working: true, done: true };

export function renderOrca(root: HTMLElement, chips: Chip[], nowMs: number, parts: Parts = {}) {
  const ind = indicator(chips, nowMs);
  const texts = orcaTexts(ind, { waiting: partOn(parts, "orca.waiting.word"), working: partOn(parts, "orca.working.word"), done: partOn(parts, "orca.done.word") });
  setPart(root, "#orca-waiting", partOn(parts, "orca.waiting") ? ind.waiting : 0, texts.waiting);
  setPart(root, "#orca-working", partOn(parts, "orca.working") ? ind.working : 0, texts.working);
  setPart(root, "#orca-done", partOn(parts, "orca.done") ? ind.done : 0, texts.done);
  const full = orcaTexts(ind, ALL_WORDS);
  root.title = [ind.waiting ? full.waiting : "", ind.working ? full.working : "", ind.done ? full.done : ""].filter(Boolean).join(" · ");
  root.querySelector("#orca-waiting")!.classList.toggle("overdue", ind.overdue);
  root.querySelector("#orca-done")!.toggleAttribute("data-bare", !partOn(parts, "orca.done.word"));
  const empty = !Array.from(root.querySelectorAll<HTMLElement>(".part")).some((part) => !part.hidden);
  const notice = root.querySelector<HTMLElement>("#island");
  root.hidden = chips.length === 0 || (empty && (notice?.hidden ?? true));
  updateLeads(root);
}

function shown(el: Element): boolean {
  return !(el as HTMLElement).hidden && !el.hasAttribute("data-dropped") && !el.hasAttribute("data-off") && !el.hasAttribute("data-part-off");
}

export type Widget = "orca" | "screen" | "system" | "gpu" | "network" | "media" | "mic" | "obs" | "tray" | "vibrance";

export type Accent = "padrao" | "azul" | "verde" | "roxo" | "rosa" | "laranja" | "vermelho" | "ciano" | "amarelo";

export type AccentSetting = Accent | `#${string}`;

export interface Show {
  chats: boolean;
  orca: boolean;
  t3: boolean;
  screen: boolean;
  system: boolean;
  gpu: boolean;
  network: boolean;
  media: boolean;
  mic: boolean;
  obs: boolean;
  tray: boolean;
  vibrance: boolean;
}

export function widgetOn(show: Show, widget: Widget): boolean {
  return widget === "orca" ? show.chats && (show.orca || show.t3) : show[widget];
}

export function toggleWidget(show: Show, widget: Widget): Show {
  if (widget !== "orca") return { ...show, [widget]: !show[widget] };
  if (widgetOn(show, widget)) return { ...show, chats: false };
  const anySource = show.orca || show.t3;
  return { ...show, chats: true, orca: anySource ? show.orca : true, t3: anySource ? show.t3 : true };
}

export function toggleSource(show: Show, source: "orca" | "t3"): Show {
  const next = !show[source];
  return { ...show, [source]: next, chats: next || show.chats };
}

export function moveItem<T>(list: T[], from: number, to: number): T[] {
  const result = list.slice();
  const [item] = result.splice(from, 1);
  result.splice(to, 0, item);
  return result;
}

export interface BarSettings {
  show: Show;
  order: Widget[];
  parts: Parts;
  chatColors?: ChatColors;
  accent: AccentSetting;
  visualizer: boolean;
  lang: Lang;
}

export const accents: Record<Accent, string> = {
  padrao: "#4c8dff",
  azul: "#4ea1ff",
  verde: "#3ccf7a",
  roxo: "#a78bfa",
  rosa: "#f472b6",
  laranja: "#fb923c",
  vermelho: "#f87171",
  ciano: "#22d3ee",
  amarelo: "#facc15",
};

const HEX_COLOR = /^#[0-9a-f]{6}$/i;

export function isCustomAccent(accent: string): boolean {
  return HEX_COLOR.test(accent);
}

const DEFAULT_BAR_INK = "rgba(232, 236, 245, 0.7)";
const DEFAULT_TINT = "#808080";

export function applyAccent(root: HTMLElement, accent: string) {
  const known = isCustomAccent(accent) || accent in accents;
  const name = known ? accent : "padrao";
  const color = isCustomAccent(name) ? name.toLowerCase() : accents[name as Accent];
  root.style.setProperty("--accent", color);
  if (name === "padrao") {
    root.style.setProperty("--accent-bar", DEFAULT_BAR_INK);
    root.style.setProperty("--tint", DEFAULT_TINT);
  } else {
    root.style.setProperty("--accent-bar", color);
    root.style.removeProperty("--tint");
  }
}

const CUSTOM_SATURATION = 0.85;
const CUSTOM_LIGHTNESS = 0.65;

export function hueToHex(hue: number): string {
  const chroma = (1 - Math.abs(2 * CUSTOM_LIGHTNESS - 1)) * CUSTOM_SATURATION;
  const sector = (((hue % 360) + 360) % 360) / 60;
  const x = chroma * (1 - Math.abs((sector % 2) - 1));
  const [r, g, b] = [
    [chroma, x, 0],
    [x, chroma, 0],
    [0, chroma, x],
    [0, x, chroma],
    [x, 0, chroma],
    [chroma, 0, x],
  ][Math.floor(sector) % 6];
  const m = CUSTOM_LIGHTNESS - chroma / 2;
  return `#${[r, g, b].map((v) => Math.round((v + m) * 255).toString(16).padStart(2, "0")).join("")}`;
}

export function hexToHue(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const max = Math.max(r, g, b);
  const delta = max - Math.min(r, g, b);
  if (delta === 0) return 0;
  const hue = max === r ? ((g - b) / delta) % 6 : max === g ? (b - r) / delta + 2 : (r - g) / delta + 4;
  return Math.round((hue * 60 + 360) % 360);
}

const widgetElements: Record<Widget, string[]> = {
  orca: ["orca"],
  screen: ["screen"],
  system: ["cpu-meter", "ram-meter"],
  gpu: ["gpu-meter"],
  network: ["net"],
  media: ["media"],
  mic: ["mic"],
  obs: ["obs"],
  tray: ["tray"],
  vibrance: ["vibrance"],
};

const showGroups: [Widget, string[]][] = (Object.keys(widgetElements) as Widget[]).map((widget) => [
  widget,
  widgetElements[widget].map((id) => `#${id}`),
]);

export function applyOrder(root: HTMLElement, order: Widget[]) {
  const seps = Array.from(root.children).filter((el) => el.classList.contains("sep"));
  const desired: Element[] = [];
  for (const widget of order) {
    const elements = widgetElements[widget].map((id) => root.querySelector(`#${id}`)).filter((el): el is Element => el !== null);
    if (elements.length === 0) continue;
    if (desired.length > 0) {
      const sep = seps.shift() ?? Object.assign(document.createElement("span"), { className: "sep" });
      desired.push(sep);
    }
    desired.push(...elements);
  }
  seps.forEach((sep) => sep.remove());
  const current = Array.from(root.children).filter((el) => desired.includes(el));
  if (current.length === desired.length && current.every((el, i) => el === desired[i])) return;
  for (const el of desired) root.appendChild(el);
}

export function applySettings(root: HTMLElement, settings: BarSettings) {
  applyShow(root, settings.show);
  applyOrder(root, settings.order);
  applyParts(root, settings.parts ?? {});
  const orca = root.querySelector<HTMLElement>("#orca");
  if (orca) applyChatColors(orca, settings.chatColors ?? DEFAULT_CHAT_COLORS);
  applyAccent(document.documentElement, settings.accent);
}

export interface ChatColors {
  waiting: string;
  working: string;
  done: string;
}

export const DEFAULT_CHAT_COLORS: ChatColors = { waiting: "padrao", working: "padrao", done: "padrao" };

function colorValue(name: string): string | null {
  if (isCustomAccent(name)) return name.toLowerCase();
  return name !== "padrao" && name in accents ? accents[name as Accent] : null;
}

export function applyChatColors(orca: HTMLElement, colors: ChatColors) {
  for (const key of ["waiting", "working", "done"] as const) {
    const value = colorValue(colors[key]);
    if (value) orca.style.setProperty(`--c-${key}`, value);
    else orca.style.removeProperty(`--c-${key}`);
  }
}

export function applyParts(root: HTMLElement, parts: Parts) {
  for (const el of root.querySelectorAll<HTMLElement | SVGElement>("[data-part]")) el.toggleAttribute("data-part-off", !partOn(parts, el.getAttribute("data-part") as PartId));
  root.querySelector("#net")?.toggleAttribute("data-no-unit", !partOn(parts, "net.unit"));
}

export function applyShow(root: HTMLElement, show: Show) {
  for (const [widget, selectors] of showGroups)
    for (const selector of selectors) root.querySelector(selector)?.toggleAttribute("data-off", !widgetOn(show, widget));
}

function updateLeads(orca: HTMLElement) {
  const parts = Array.from(orca.querySelectorAll<HTMLElement>(".part")).filter(shown);
  parts.forEach((part, i) => {
    const lead = part.querySelector<HTMLElement>(".lead");
    if (lead) lead.hidden = i === 0;
  });
}

export interface UpdateOffer {
  version: string;
  notes: string | null;
}

const TOOLTIP_ITEMS = 5;

export function updateTooltip(version: string, notes: string | null): string {
  const all = (notes ?? "")
    .split(/\r?\n/)
    .map((line) => line.trim().replace(/\*\*|__|`/g, ""))
    .filter((line) => line.length > 0);
  const items = all.filter((line) => /^[-*]\s+/.test(line));
  const picked = (items.length > 0 ? items : all).map((line) => line.replace(/^[-*]\s+/, "• "));
  const lines = picked.length > TOOLTIP_ITEMS ? [...picked.slice(0, TOOLTIP_ITEMS), texts().andMore(picked.length - TOOLTIP_ITEMS)] : picked;
  if (lines.length === 0) return `${texts().versionAvailable(version)}. ${texts().clickToUpdate}`;
  return `${texts().versionAvailable(version)}\n\n${lines.join("\n")}\n\n${texts().clickToUpdate}`;
}

export interface ObsStatus {
  connected: boolean;
  recording: boolean;
  recordMs: number;
  streaming: boolean;
  streamMs: number;
  issue?: ObsIssue | null;
}

export type ObsIssue = "serverOff" | "wrongPassword" | "unreachable";

export function formatDuration(ms: number): string {
  const total = Math.floor(ms / 1000);
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = String(total % 60).padStart(2, "0");
  return hours > 0 ? `${hours}:${String(minutes).padStart(2, "0")}:${seconds}` : `${minutes}:${seconds}`;
}


function obsPart(text: string, on: boolean): HTMLElement {
  const part = document.createElement("span");
  part.className = "obs-part";
  const dot = document.createElement("span");
  dot.className = on ? "obs-dot on" : "obs-dot";
  part.append(dot, text);
  return part;
}

function obsText(label: string, ms: number, parts: Parts): string {
  return [partOn(parts, "obs.label") ? label : "", partOn(parts, "obs.time") ? formatDuration(ms) : ""].filter(Boolean).join(" ");
}

export function renderObs(el: HTMLElement, status: ObsStatus | null, settings: Parts = {}) {
  el.hidden = status === null;
  if (!status) return;
  const parts: HTMLElement[] = [];
  if (status.streaming) parts.push(obsPart(obsText("LIVE", status.streamMs, settings), true));
  if (status.recording) parts.push(obsPart(obsText("REC", status.recordMs, settings), true));
  const live = parts.length > 0;
  el.classList.toggle("live", live);
  el.replaceChildren(...(live ? parts : [obsPart("OBS", false)]));
  el.title = !status.connected ? texts().obsIssues[status.issue ?? "serverOff"] : live ? texts().obsLive : texts().obsOpen;
}

export function renderMic(el: HTMLElement, muted: boolean | null) {
  el.hidden = muted === null;
  el.classList.toggle("muted", muted === true);
  el.title = muted ? texts().micMuted : texts().micOn;
  el.setAttribute("aria-label", el.title);
}

export function renderScreen(root: HTMLElement, status: ScreenStatus) {
  root.classList.toggle("stale", status.stale);
  const icon = root.querySelector<HTMLImageElement>("#screen-icon")!;
  if (status.favicon && icon.getAttribute("src") !== status.favicon) icon.src = status.favicon;
  setText(root.querySelector("#screen-online")!, formatOnline(status.online));
  root.title = `${formatOnline(status.online)} online`;
}

function setMeter(root: HTMLElement, meterId: string, valueId: string, value: string, title: string) {
  const meter = root.querySelector<HTMLElement>(`#${meterId}`)!;
  setText(meter.querySelector(`#${valueId}`)!, value);
  meter.title = title;
}

export function renderSystem(root: HTMLElement, stats: SystemStats, parts: Parts = {}) {
  setMeter(root, "cpu-meter", "cpu", `${stats.cpuPercent}%`, `CPU ${stats.cpuPercent}%`);
  setMeter(root, "ram-meter", "ram", partOn(parts, "ram.percent") ? `${stats.ramPercent}%` : `${stats.ramUsedGb} GB`, `RAM ${stats.ramUsedGb} GB (${stats.ramPercent}%)`);
  const gpu = root.querySelector<HTMLElement>("#gpu-meter")!;
  gpu.hidden = stats.gpuPercent === null;
  if (stats.gpuPercent !== null) setMeter(root, "gpu-meter", "gpu", `${stats.gpuPercent}%`, `GPU ${stats.gpuPercent}%`);
  const net = root.querySelector<HTMLElement>("#net")!;
  net.hidden = stats.net === null;
  if (stats.net !== null) {
    setText(net.querySelector("#net-down")!, formatRate(stats.net.downBps, partOn(parts, "net.unit")));
    setText(net.querySelector("#net-up")!, formatRate(stats.net.upBps, partOn(parts, "net.unit")));
    net.title = `↓ ${formatRate(stats.net.downBps, true)} ↑ ${formatRate(stats.net.upBps, true)}`;
  }
}

export const dropOrder = ["#orca-done", "#media-title", "#net", "#online-word", "#gpu-meter", "#orca-working", "#media", "#ram-meter", "#cpu-meter", "#vibrance", "#tray", "#obs", "#mic"];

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

export const EQ_FLOOR = 0.02;

export function applySpectrum(media: HTMLElement, values: number[], playing: boolean, enabled: boolean) {
  const eq = media.querySelector<HTMLElement>(".eq");
  const note = media.querySelector<SVGElement>(".note");
  if (!eq || !note) return;
  const moving = enabled && playing && values.some((value) => value > EQ_FLOOR);
  eq.hidden = !moving;
  note.style.display = moving ? "none" : "";
  if (!moving) return;
  eq.querySelectorAll<HTMLElement>("i").forEach((bar, i) => {
    bar.style.transform = `scaleY(${Math.max(0.15, values[i] ?? 0)})`;
  });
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
