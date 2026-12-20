import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { startDrag as startFileDrag } from "@crabnebula/tauri-plugin-drag";
import { TrayItem, trayRow } from "./tray";
import { VIBRANCE_ICON, VibrancePanel, type VibranceStatus } from "./vibrance";
import { type PartSpec, type Parts, canToggle, itemParts, partOn, previewText, togglePart } from "./parts";
import { Lang, LanguageSetting, languageOptions, localize, replyError, setLang, texts } from "./i18n";
import { Accent, AccentSetting, BarSettings, ChatColors, DEFAULT_CHAT_COLORS, Chip, accents, applyAccent, chipTitle, hexToHue, hueToHex, isCustomAccent, toggleSource, toggleWidget, widgetOn, MediaDetails, OVERDUE_MS, ProcRow, Show, TopProcesses, Widget, formatClock, formatMemory, moveItem, panelSections, rowTime, sourceNames } from "./render";

type PanelKind = "orca" | "system" | "media" | "settings" | "tray" | "vibrance";

interface Config {
  show: Show;
  order: Widget[];
  monitors: "all" | "primary";
  parts: Parts;
  chat_colors: ChatColors;
  notify_waiting: boolean;
  notify_done: boolean;
  notify_sound: boolean;
  autostart: boolean;
  accent: AccentSetting;
  visualizer: boolean;
  language: LanguageSetting;
  [key: string]: unknown;
}
type ReplyMode = "reply" | "hint" | "none";

interface Row {
  el: HTMLElement;
  dot: HTMLElement;
  title: HTMLElement;
  time: HTMLElement;
  meta: HTMLElement;
  tag: HTMLElement;
  place: HTMLElement;
  msg: HTMLElement;
  box: HTMLElement;
  mode: ReplyMode | null;
  input: HTMLInputElement | null;
  status: HTMLElement | null;
}

interface Snapshot {
  chips: Chip[];
  settings: BarSettings;
}

const card = document.getElementById("card")!;
const orcaView = document.getElementById("orca-view")!;
const systemView = document.getElementById("system-view")!;
const mediaView = document.getElementById("media-view")!;
const settingsView = document.getElementById("settings-view")!;
const trayView = document.getElementById("tray-view")!;
const vibranceView = document.getElementById("vibrance-view")!;
const vibrance = new VibrancePanel(vibranceView, reportHeight);
let trayDragging = false;
let config: Config | null = null;
let version = "";
const art = document.getElementById("art") as HTMLImageElement;
let artKey = "";
const volumeRow = mediaView.querySelector<HTMLElement>(".media-volume")!;
const volumeLabel = mediaView.querySelector<HTMLElement>(".media-volume-label")!;
const volumeInput = document.getElementById("m-volume") as HTMLInputElement;
const volumeValue = document.getElementById("m-volume-value")!;
let volumeTouchedAt = 0;
const VOLUME_HOLD_MS = 1500;

function showVolume(percent: number) {
  volumeInput.value = String(percent);
  volumeInput.style.setProperty("--fill", `${percent}%`);
  setText(volumeValue, `${percent}%`);
}

function setVolume(percent: number) {
  const clamped = Math.max(0, Math.min(100, Math.round(percent)));
  volumeTouchedAt = Date.now();
  showVolume(clamped);
  invoke("media_volume", { level: clamped / 100 });
}
let mediaShape = "";
const rows = new Map<string, Row>();
let kind: PanelKind | null = null;
let chips: Chip[] = [];
let structure = "";

function el<K extends keyof HTMLElementTagNameMap>(tag: K, className = ""): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className) node.className = className;
  return node;
}

function setText(node: Element, text: string) {
  if (node.textContent !== text) node.textContent = text;
}

function reportHeight() {
  const send = () => invoke("panel_height", { height: card.scrollHeight + card.offsetHeight - card.clientHeight });
  if (document.visibilityState === "hidden") send();
  else requestAnimationFrame(send);
}

function closePanel() {
  invoke("hide_panel");
}

function createRow(chip: Chip): Row {
  const row: Row = {
    el: el("div", "row"),
    dot: el("span", "dot"),
    title: el("span", "title"),
    time: el("span", "time"),
    meta: el("div", "meta"),
    tag: el("span", "tag"),
    place: el("span"),
    msg: el("div", "msg"),
    box: el("div", "reply-box"),
    mode: null,
    input: null,
    status: null,
  };
  const body = el("div", "body");
  const head = el("div", "head");
  head.append(row.title, row.time);
  row.tag.textContent = sourceNames[chip.source];
  row.meta.append(row.tag, row.place);
  body.append(head, row.meta, row.msg, row.box);
  row.el.append(row.dot, body);
  row.el.addEventListener("click", (event) => {
    if ((event.target as HTMLElement).closest(".reply-box")) return;
    invoke("open_chat", { source: chip.source, id: chip.id });
    closePanel();
  });
  rows.set(chip.id, row);
  return row;
}

function replyMode(chip: Chip): ReplyMode {
  if (chip.canReply) return "reply";
  return chip.state === "waiting" ? "hint" : "none";
}

function buildReply(row: Row, chip: Chip, mode: ReplyMode) {
  row.box.replaceChildren();
  row.input = null;
  row.status = null;
  row.mode = mode;
  row.box.hidden = mode === "none";
  if (mode === "hint") {
    const hint = el("div", "hint");
    hint.textContent = texts().replyIn(sourceNames[chip.source]);
    row.box.append(hint);
    row.box.classList.remove("reply-box");
    return;
  }
  row.box.classList.add("reply-box");
  if (mode === "none") return;
  const input = el("input");
  input.placeholder = texts().replyPlaceholder;
  input.spellcheck = false;
  const status = el("div", "status");
  status.hidden = true;
  input.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" || input.disabled) return;
    event.preventDefault();
    send(chip, input, status);
  });
  row.box.append(input, status);
  row.input = input;
  row.status = status;
}

function send(chip: Chip, input: HTMLInputElement, status: HTMLElement) {
  input.disabled = true;
  status.hidden = true;
  invoke("reply", { source: chip.source, id: chip.id, text: input.value })
    .then(() => {
      input.value = "";
      showStatus(status, texts().sent, "ok");
    })
    .catch((error) => showStatus(status, replyError(error), "err"))
    .finally(() => {
      input.disabled = false;
      input.focus();
    });
}

function showStatus(status: HTMLElement, text: string, tone: "ok" | "err") {
  status.textContent = text;
  status.className = `status ${tone}`;
  status.hidden = false;
  reportHeight();
}

function updateRow(row: Row, chip: Chip, nowMs: number) {
  const overdue = chip.state === "waiting" && nowMs - chip.updatedAtMs >= OVERDUE_MS;
  row.dot.className = `dot ${chip.state}${overdue || chip.failed ? " overdue" : ""}`;
  setText(row.title, chipTitle(chip));
  setText(row.time, rowTime(chip, nowMs));
  row.time.classList.toggle("overdue", overdue || chip.failed);
  setText(row.place, [chip.repo, chip.workspace].filter(Boolean).join(" · "));
  setText(row.msg, chip.lastMessage);
  row.msg.hidden = !chip.lastMessage;
  const mode = replyMode(chip);
  if (row.mode !== mode) buildReply(row, chip, mode);
}

function renderOrca() {
  const nowMs = Date.now();
  const sections = panelSections(chips);
  const ids = new Set(chips.map((c) => c.id));
  for (const id of Array.from(rows.keys())) if (!ids.has(id)) rows.delete(id);
  for (const chip of chips) updateRow(rows.get(chip.id) ?? createRow(chip), chip, nowMs);
  const next = sections.map((s) => `${s.title}:${s.chips.map((c) => c.id).join(",")}`).join("|");
  if (next !== structure) {
    structure = next;
    const focused = document.activeElement instanceof HTMLInputElement ? document.activeElement : null;
    const selection = focused ? [focused.selectionStart, focused.selectionEnd] : null;
    orcaView.replaceChildren();
    if (sections.length === 0) {
      const empty = el("div", "empty");
      empty.textContent = texts().noChats;
      orcaView.append(empty);
    }
    for (const section of sections) {
      const title = el("h4");
      title.textContent = section.title;
      orcaView.append(title, ...section.chips.map((c) => rows.get(c.id)!.el));
    }
    if (focused && focused.isConnected) {
      focused.focus();
      if (selection) focused.setSelectionRange(selection[0], selection[1]);
    }
  }
  reportHeight();
}

function processList(title: string, rows: ProcRow[], value: (row: ProcRow) => string): HTMLElement[] {
  const heading = el("h4");
  heading.textContent = title;
  return [
    heading,
    ...rows.map((row) => {
      const line = el("div", "proc");
      const name = el("span", "proc-name");
      name.textContent = row.count > 1 ? `${row.name} (${row.count})` : row.name;
      const amount = el("span", "proc-value");
      amount.textContent = value(row);
      line.append(name, amount);
      return line;
    }),
  ];
}

function renderSystem(top: TopProcesses | null) {
  if (!top) {
    const loading = el("div", "empty");
    loading.textContent = texts().measuring;
    systemView.replaceChildren(loading);
  } else {
    systemView.replaceChildren(
      ...processList("CPU", top.cpu, (row) => `${Math.round(row.cpuPercent)}%`),
      ...processList(texts().memory, top.memory, (row) => formatMemory(row.memoryMb)),
    );
  }
  reportHeight();
}

function setLine(id: string, text: string) {
  const node = document.getElementById(id)!;
  setText(node, text);
  node.hidden = !text;
}

function renderMedia(details: MediaDetails | null) {
  mediaView.classList.toggle("is-empty", details === null);
  if (details) {
    setLine("m-title", details.title);
    setLine("m-artist", details.artist);
    setLine("m-album", details.album && details.album !== details.title ? details.album : "");
    setLine("m-app", details.app);
    mediaView.classList.toggle("playing", details.playing);
    const ratio = details.durationMs > 0 ? Math.min(details.positionMs / details.durationMs, 1) : 0;
    (document.getElementById("m-fill") as HTMLElement).style.width = `${(ratio * 100).toFixed(2)}%`;
    setText(document.getElementById("m-pos")!, formatClock(details.positionMs));
    setText(document.getElementById("m-dur")!, details.durationMs > 0 ? formatClock(details.durationMs) : "");
    mediaView.querySelector<HTMLElement>(".media-progress")!.hidden = details.durationMs === 0;
    const hadVolume = !volumeRow.hidden;
    volumeRow.hidden = details.volume === null;
    volumeLabel.hidden = volumeRow.hidden;
    if (details.volume !== null && Date.now() - volumeTouchedAt > VOLUME_HOLD_MS) showVolume(Math.round(details.volume * 100));
    if (hadVolume !== !volumeRow.hidden) reportHeight();
    if (details.artKey !== artKey) {
      artKey = details.artKey;
      invoke<string | null>("media_art", { key: details.artKey }).then((data) => {
        if (artKey !== details.artKey) return;
        art.hidden = !data;
        document.getElementById("art-placeholder")!.toggleAttribute("hidden", !!data);
        if (data) art.src = data;
        else art.removeAttribute("src");
      });
    }
  }
  const shape = details ? `${details.title}|${details.artist}|${details.album}|${details.durationMs > 0}` : "";
  if (shape !== mediaShape) {
    mediaShape = shape;
    reportHeight();
  }
}

const chipIcons: Record<Widget, string> = {
  orca: '<path d="M3 4h10v7H7l-3 2.5V11H3z"/>',
  screen: '<circle cx="8" cy="8" r="5.5"/><path d="M2.5 8h11M8 2.5c2 2 2 9 0 11M8 2.5c-2 2-2 9 0 11"/>',
  system: '<rect x="4" y="4" width="8" height="8" rx="1.5"/><path d="M6 1.5v2M10 1.5v2M6 12.5v2M10 12.5v2"/>',
  gpu: '<rect x="1.5" y="3.5" width="13" height="8" rx="1.5"/><circle cx="6" cy="7.5" r="2"/><path d="M10 6h2.5M10 9h2.5"/>',
  network: '<path d="M5 2.5v11M2.5 11 5 13.5 7.5 11M11 13.5v-11M8.5 5 11 2.5 13.5 5"/>',
  media: '<path d="M6 12V3.5l7-1.5v8.5"/><circle cx="4.5" cy="12" r="1.5"/><circle cx="11.5" cy="10.5" r="1.5"/>',
  mic: '<rect x="5.5" y="1.5" width="5" height="8.5" rx="2.5"/><path d="M3 7.5a5 5 0 0 0 10 0M8 12.5V15"/>',
  obs: '<circle cx="8" cy="8" r="5.5"/><circle cx="8" cy="8" r="2"/>',
  tray: '<path d="M1.5 9.5l2-6h9l2 6v3a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1z"/><path d="M1.5 9.5h4l1 1.5h3l1-1.5h4"/>',
  vibrance: VIBRANCE_ICON,
};

const DRAG_THRESHOLD = 4;

function group(title: string, ...children: HTMLElement[]): HTMLElement {
  const section = el("section", "set-group");
  const head = el("div", "set-head");
  head.textContent = title;
  section.append(head, ...children);
  return section;
}

function switchButton(on: boolean, disabled: boolean, change: (next: boolean) => void): HTMLButtonElement {
  const button = el("button", "switch");
  button.setAttribute("role", "switch");
  button.setAttribute("aria-checked", String(on));
  button.disabled = disabled;
  button.append(el("span", "knob"));
  button.addEventListener("click", () => change(!on));
  return button;
}

function settingRow(label: string, on: boolean, change: (next: boolean) => void, disabled = false, detail = ""): HTMLElement {
  const row = el("label", "setting");
  const name = el("span", "setting-name");
  name.textContent = label;
  if (detail) {
    const note = el("span", "setting-detail");
    note.textContent = detail;
    name.append(note);
  }
  const toggle = switchButton(on, disabled, change);
  toggle.setAttribute("aria-label", label);
  row.append(name, toggle);
  row.classList.toggle("disabled", disabled);
  return row;
}

function save(next: Config) {
  config = next;
  applyAccent(document.documentElement, next.accent);
  invoke<Config>("set_settings", { config: next }).then((stored) => {
    config = stored;
    if (kind === "settings") renderSettings();
  });
}

function widgetChip(widget: Widget, current: Config): HTMLButtonElement {
  const on = widgetOn(current.show, widget);
  const chip = el("button", on ? "bar-chip" : "bar-chip off");
  chip.classList.toggle("selected", selected === widget);
  chip.dataset.widget = widget;
  if (selected === widget) chip.setAttribute("aria-current", "true");
  chip.title = texts().widgetHint(texts().widgets[widget], on);
  chip.innerHTML = `<svg viewBox="0 0 16 16" aria-hidden="true">${chipIcons[widget]}</svg>`;
  chip.append(texts().chips[widget]);
  return chip;
}

function miniBar(current: Config): HTMLElement {
  const bar = el("div", "mini-bar");
  bar.setAttribute("role", "group");
  bar.setAttribute("aria-label", texts().barParts);
  for (const widget of current.order) {
    const chip = widgetChip(widget, current);
    chip.addEventListener("pointerdown", (event) => startDrag(event, bar, chip, current));
    chip.addEventListener("keydown", (event) => {
      const step = event.key === "ArrowLeft" ? -1 : event.key === "ArrowRight" ? 1 : 0;
      const from = current.order.indexOf(widget);
      const to = from + step;
      if (!step || !event.altKey || to < 0 || to >= current.order.length) return;
      event.preventDefault();
      save({ ...current, order: moveItem(current.order, from, to) });
    });
    chip.addEventListener("click", () => {
      if (performance.now() < suppressClickUntil) return;
      selected = widget;
      renderSettings();
    });
    bar.append(chip);
  }
  return bar;
}

let suppressClickUntil = 0;
let selected: Widget | null = null;
let refocus: string | null = null;

function pieceButton(current: Config, widget: Widget, piece: PartSpec): HTMLButtonElement {
  const button = el("button", "piece");
  button.textContent = piece.sample();
  const on = piece.id === null || partOn(current.parts, piece.id);
  const parentOff = piece.parent !== null && !partOn(current.parts, piece.parent);
  button.setAttribute("aria-pressed", String(on));
  button.classList.toggle("fixed", piece.id === null);
  button.classList.toggle("dim", parentOff);
  const allowed = piece.id !== null && canToggle(current.parts, widget, piece.id);
  button.disabled = !allowed;
  button.title = piece.id !== null && !allowed && !parentOff ? texts().lastPiece : piece.label();
  button.setAttribute("aria-label", piece.label());
  button.dataset.key = piece.key;
  const id = piece.id;
  if (id !== null)
    button.addEventListener("click", () => {
      refocus = document.activeElement === button ? piece.key : null;
      save({ ...current, parts: togglePart(current.parts, id) });
    });
  return button;
}

const TODAY_WAITING = "#ffb02e";

function chatColorRow(current: Config, key: keyof ChatColors, label: string): HTMLElement {
  const colors = current.chat_colors ?? DEFAULT_CHAT_COLORS;
  const row = el("div", "chat-color");
  row.setAttribute("role", "radiogroup");
  row.setAttribute("aria-label", label);
  const name = el("span", "chat-color-name");
  name.textContent = label;
  const swatches = el("div", "swatches");
  for (const accent of Object.keys(accents) as Accent[]) {
    const button = el("button", accent === "padrao" && key !== "waiting" ? "swatch padrao" : "swatch");
    if (accent !== "padrao") button.style.background = accents[accent];
    else if (key === "waiting") button.style.background = TODAY_WAITING;
    button.title = texts().accents[accent];
    button.setAttribute("role", "radio");
    button.setAttribute("aria-label", texts().accents[accent]);
    button.setAttribute("aria-checked", String(colors[key] === accent));
    button.addEventListener("click", () => {
      if (colors[key] !== accent) save({ ...current, chat_colors: { ...colors, [key]: accent } });
    });
    swatches.append(button);
  }
  row.append(name, swatches);
  return row;
}

function partsEditor(current: Config): HTMLElement {
  const box = el("div", "parts-editor");
  if (selected === null) {
    const hint = el("div", "set-help parts-hint");
    hint.textContent = texts().partsHint;
    box.append(hint);
    return box;
  }
  const widget = selected;
  const name = el("div", "parts-name");
  name.textContent = texts().widgets[widget];
  box.append(name, settingRow(texts().showOnBar, widgetOn(current.show, widget), () => save({ ...current, show: toggleWidget(current.show, widget) })));
  const pieces = itemParts[widget];
  if (pieces.length > 0) {
    const row = el("div", "pieces");
    row.append(...pieces.map((piece) => pieceButton(current, widget, piece)));
    const preview = el("div", "parts-preview");
    preview.textContent = previewText(current.parts, widget);
    box.append(row, preview);
  }
  if (widget === "system") {
    box.append(settingRow(texts().ramPercent, partOn(current.parts, "ram.percent"), (next) => save({ ...current, parts: { ...current.parts, "ram.percent": next } })));
  }
  if (widget === "orca") {
    box.append(
      chatColorRow(current, "waiting", texts().sectionWaiting),
      chatColorRow(current, "working", texts().sectionWorking),
      chatColorRow(current, "done", texts().sectionDone),
    );
  }
  return box;
}

const SETTLE_MS = 180;
const SETTLE_EASE = "cubic-bezier(0.2, 0.8, 0.2, 1)";

function slideSiblings(bar: HTMLElement, mutate: () => void) {
  const items = Array.from(bar.children) as HTMLElement[];
  const before = new Map(items.map((item) => [item, item.getBoundingClientRect()]));
  mutate();
  for (const item of items) {
    const old = before.get(item)!;
    const now = item.getBoundingClientRect();
    const dx = old.left - now.left;
    const dy = old.top - now.top;
    if (!dx && !dy) continue;
    item.style.transition = "none";
    item.style.transform = `translate(${dx}px, ${dy}px)`;
    requestAnimationFrame(() => {
      item.style.transition = `transform ${SETTLE_MS}ms ${SETTLE_EASE}`;
      item.style.transform = "";
    });
    window.setTimeout(() => {
      if (!item.style.transform) item.style.transition = "";
    }, SETTLE_MS + 40);
  }
}

function slotUnder(bar: HTMLElement, chip: HTMLElement, x: number, y: number): { target: HTMLElement; after: boolean } | null {
  const origin = bar.getBoundingClientRect();
  const px = x - origin.left - bar.clientLeft;
  const py = y - origin.top - bar.clientTop;
  for (const other of Array.from(bar.children) as HTMLElement[]) {
    if (other === chip) continue;
    const inRow = py >= other.offsetTop - 3 && py <= other.offsetTop + other.offsetHeight + 3;
    if (inRow && px >= other.offsetLeft && px <= other.offsetLeft + other.offsetWidth)
      return { target: other, after: px >= other.offsetLeft + other.offsetWidth / 2 };
  }
  return null;
}

function startDrag(event: PointerEvent, bar: HTMLElement, chip: HTMLElement, current: Config) {
  if (event.button !== 0) return;
  event.preventDefault();
  const startX = event.clientX;
  const startY = event.clientY;
  const grab = chip.getBoundingClientRect();
  const offsetX = startX - grab.left;
  const offsetY = startY - grab.top;
  let ghost: HTMLElement | null = null;
  const place = (x: number, y: number) => {
    if (ghost) ghost.style.translate = `${x - offsetX}px ${y - offsetY}px`;
  };
  const move = (moveEvent: PointerEvent) => {
    if (!ghost) {
      if (Math.hypot(moveEvent.clientX - startX, moveEvent.clientY - startY) < DRAG_THRESHOLD) return;
      ghost = chip.cloneNode(true) as HTMLElement;
      ghost.classList.add("ghost");
      ghost.style.width = `${grab.width}px`;
      ghost.style.height = `${grab.height}px`;
      card.append(ghost);
      chip.classList.add("placeholder");
      bar.classList.add("sorting");
      document.body.classList.add("grabbing");
      requestAnimationFrame(() => ghost?.classList.add("lifted"));
    }
    place(moveEvent.clientX, moveEvent.clientY);
    const slot = slotUnder(bar, chip, moveEvent.clientX, moveEvent.clientY);
    if (!slot) return;
    const anchor = slot.after ? slot.target.nextSibling : slot.target;
    if (anchor === chip || chip.nextSibling === anchor) return;
    slideSiblings(bar, () => bar.insertBefore(chip, anchor));
  };
  const end = () => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", end);
    window.removeEventListener("pointercancel", end);
    if (!ghost) return;
    const flying = ghost;
    suppressClickUntil = performance.now() + 300;
    document.body.classList.remove("grabbing");
    const home = chip.getBoundingClientRect();
    flying.classList.remove("lifted");
    flying.style.transition = `translate ${SETTLE_MS}ms ${SETTLE_EASE}, scale ${SETTLE_MS}ms ${SETTLE_EASE}, rotate ${SETTLE_MS}ms ${SETTLE_EASE}, box-shadow ${SETTLE_MS}ms ${SETTLE_EASE}`;
    flying.style.translate = `${home.left}px ${home.top}px`;
    window.setTimeout(() => {
      flying.remove();
      chip.classList.remove("placeholder");
      bar.classList.remove("sorting");
      const order = Array.from(bar.children).map((child) => (child as HTMLElement).dataset.widget as Widget);
      const from = current.order.indexOf(chip.dataset.widget as Widget);
      const to = order.indexOf(chip.dataset.widget as Widget);
      if (from !== to) save({ ...current, order: moveItem(current.order, from, to) });
    }, SETTLE_MS);
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", end);
  window.addEventListener("pointercancel", end);
}

function chatPills(current: Config): HTMLElement {
  const pills = el("div", "pills");
  const sources: ["orca" | "t3", string][] = [
    ["orca", "Orca"],
    ["t3", "T3 Code"],
  ];
  for (const [key, label] of sources) {
    const pill = el("button", "pill");
    pill.textContent = label;
    pill.setAttribute("aria-pressed", String(current.show[key]));
    pill.addEventListener("click", () => save({ ...current, show: toggleSource(current.show, key) }));
    pills.append(pill);
  }
  return pills;
}

function monitorChoice(current: Config): HTMLElement {
  const segment = el("div", "segment");
  segment.setAttribute("role", "radiogroup");
  segment.setAttribute("aria-label", texts().monitors);
  const options: [Config["monitors"], string][] = [
    ["all", texts().monitorsAll],
    ["primary", texts().monitorsPrimary],
  ];
  for (const [value, label] of options) {
    const button = el("button", "segment-option");
    button.textContent = label;
    button.setAttribute("role", "radio");
    button.setAttribute("aria-checked", String(current.monitors === value));
    button.addEventListener("click", () => {
      if (current.monitors !== value) save({ ...current, monitors: value });
    });
    segment.append(button);
  }
  return segment;
}

function languageChoice(current: Config): HTMLElement {
  const segment = el("div", "segment");
  segment.setAttribute("role", "radiogroup");
  segment.setAttribute("aria-label", texts().language);
  for (const [value, label] of languageOptions()) {
    const button = el("button", "segment-option");
    button.textContent = label;
    button.setAttribute("role", "radio");
    button.setAttribute("aria-checked", String(current.language === value));
    button.addEventListener("click", () => {
      if (current.language !== value) save({ ...current, language: value });
    });
    segment.append(button);
  }
  return segment;
}

let customOpen = false;

function accentChoice(current: Config): HTMLElement[] {
  const custom = isCustomAccent(current.accent);
  const swatches = el("div", "swatches");
  swatches.setAttribute("role", "radiogroup");
  swatches.setAttribute("aria-label", texts().accentColor);
  for (const accent of Object.keys(accents) as Accent[]) {
    const button = el("button", accent === "padrao" ? "swatch padrao" : "swatch");
    if (accent !== "padrao") button.style.background = accents[accent];
    button.title = texts().accents[accent];
    button.setAttribute("role", "radio");
    button.setAttribute("aria-label", texts().accents[accent]);
    button.setAttribute("aria-checked", String(current.accent === accent));
    button.addEventListener("click", () => {
      customOpen = false;
      if (current.accent !== accent) save({ ...current, accent });
      else renderSettings();
    });
    swatches.append(button);
  }
  const customButton = el("button", "swatch custom");
  customButton.title = texts().custom;
  customButton.setAttribute("role", "radio");
  customButton.setAttribute("aria-label", texts().customColor);
  customButton.setAttribute("aria-checked", String(custom));
  if (custom) customButton.style.setProperty("--custom", current.accent);
  customButton.addEventListener("click", () => {
    customOpen = true;
    if (!custom) save({ ...current, accent: hueToHex(hexToHue(accents.azul)) as AccentSetting });
    else renderSettings();
  });
  swatches.append(customButton);
  if (!custom || !customOpen) return [swatches];
  const slider = el("input", "hue-slider");
  slider.type = "range";
  slider.min = "0";
  slider.max = "359";
  slider.value = String(hexToHue(current.accent));
  slider.setAttribute("aria-label", texts().pickColor);
  slider.addEventListener("input", () => {
    const color = hueToHex(Number(slider.value));
    applyAccent(document.documentElement, color);
    customButton.style.setProperty("--custom", color);
  });
  slider.addEventListener("change", () => save({ ...current, accent: hueToHex(Number(slider.value)) as AccentSetting }));
  const row = el("div", "hue-row");
  row.append(slider);
  return [swatches, row];
}

function checkForUpdate(button: HTMLButtonElement, status: HTMLElement) {
  button.disabled = true;
  status.classList.remove("err");
  status.textContent = texts().checking;
  reportHeight();
  invoke<string | null>("check_update")
    .then((found) => {
      if (found) {
        status.textContent = texts().updatingTo(found);
        invoke("install_update");
      } else {
        status.textContent = texts().upToDate;
        button.disabled = false;
      }
    })
    .catch(() => {
      status.classList.add("err");
      status.textContent = texts().updateCheckFailed;
      button.disabled = false;
    })
    .finally(reportHeight);
}

function renderSettings() {
  if (!config) return;
  const current = config;
  const noChats = !widgetOn(current.show, "orca");
  const title = el("div", "set-title");
  const titleText = el("span");
  titleText.textContent = texts().settings;
  const titleVersion = el("span", "set-version");
  titleVersion.textContent = version;
  title.append(titleText, titleVersion);
  const help = el("div", "set-help");
  help.textContent = texts().settingsHelp;
  const notices: HTMLElement[] = [
    settingRow(texts().notifyWaiting, current.notify_waiting, (next) => save({ ...current, notify_waiting: next }), noChats),
    settingRow(texts().notifyDone, current.notify_done, (next) => save({ ...current, notify_done: next }), noChats),
    settingRow(texts().notifySound, current.notify_sound, (next) => save({ ...current, notify_sound: next }), noChats),
  ];
  if (noChats) {
    const hint = el("div", "set-help");
    hint.textContent = texts().noticesNeedChats;
    notices.push(hint);
  }
  const footer = el("div", "set-footer");
  const checkButton = el("button", "link-button");
  checkButton.textContent = texts().checkForUpdate;
  const checkStatus = el("div", "set-help set-status");
  checkButton.addEventListener("click", () => checkForUpdate(checkButton, checkStatus));
  footer.append(checkButton);
  settingsView.replaceChildren(
    title,
    miniBar(current),
    help,
    partsEditor(current),
    group(texts().chatsGroup, chatPills(current)),
    group(texts().monitors, monitorChoice(current)),
    group(
      texts().appearance,
      ...accentChoice(current),
      settingRow(texts().visualizer, current.visualizer, (next) => save({ ...current, visualizer: next })),
    ),
    group(texts().language, languageChoice(current)),
    group(texts().notices, ...notices),
    settingRow(texts().startWithWindows, current.autostart, (next) => save({ ...current, autostart: next })),
    footer,
    checkStatus,
  );
  if (refocus) {
    settingsView.querySelector<HTMLElement>(`.piece[data-key="${refocus}"]`)?.focus();
    refocus = null;
  }
  reportHeight();
}

async function renderTray() {
  const items = await invoke<TrayItem[]>("tray_list");
  if (kind !== "tray") return;
  const title = el("div", "set-title");
  title.textContent = texts().tray;
  const list = el("div", "tray-list");
  if (items.length === 0) {
    const empty = el("div", "empty");
    empty.textContent = texts().trayEmpty;
    list.append(empty);
  }
  for (const item of items) {
    const row = trayRow(item);
    row.querySelector(".tray-remove")!.addEventListener("click", () => invoke("tray_remove", { path: item.path }));
    row.addEventListener("dblclick", () => invoke("tray_open", { path: item.path }));
    row.addEventListener("pointerdown", (down) => {
      if (down.button !== 0 || (down.target as Element).closest(".tray-remove")) return;
      const move = (event: PointerEvent) => {
        if (Math.hypot(event.clientX - down.clientX, event.clientY - down.clientY) < DRAG_THRESHOLD) return;
        stop();
        trayDragging = true;
        invoke<string>("drag_icon")
          .then((icon) => startFileDrag({ item: [item.path], icon, mode: "copy" }, () => (trayDragging = false)))
          .catch(() => (trayDragging = false));
      };
      const stop = () => {
        window.removeEventListener("pointermove", move);
        window.removeEventListener("pointerup", stop);
      };
      window.addEventListener("pointermove", move);
      window.addEventListener("pointerup", stop);
    });
    list.append(row);
  }
  const children: HTMLElement[] = [title, list];
  if (items.length > 0) {
    const footer = el("div", "set-footer");
    const clear = el("button", "link-button");
    clear.textContent = texts().trayClear;
    clear.addEventListener("click", () => invoke("tray_clear"));
    footer.append(clear);
    children.push(footer);
  }
  trayView.replaceChildren(...children);
  reportHeight();
}

function show(next: PanelKind) {
  if (next === "settings" && kind !== "settings") selected = null;
  kind = next;
  orcaView.hidden = kind !== "orca";
  systemView.hidden = kind !== "system";
  mediaView.hidden = kind !== "media";
  settingsView.hidden = kind !== "settings";
  trayView.hidden = kind !== "tray";
  vibranceView.hidden = kind !== "vibrance";
  if (kind === "orca") renderOrca();
  else if (kind === "system") renderSystem(null);
  else if (kind === "tray") renderTray();
  else if (kind === "vibrance") vibrance.open();
  else if (kind === "settings") {
    renderSettings();
    invoke<Config>("get_settings").then((stored) => {
      config = stored;
      if (kind === "settings") renderSettings();
    });
  }
  else {
    mediaShape = "-";
    renderMedia(null);
  }
}

function applyLanguage(lang: Lang) {
  if (!setLang(lang)) return;
  localize(document);
  structure = "";
  for (const row of rows.values()) row.mode = null;
  if (kind === "orca") renderOrca();
  else if (kind === "settings") renderSettings();
  else if (kind === "vibrance") vibrance.render();
}

async function start() {
  const snapshot = await invoke<Snapshot>("snapshot");
  chips = snapshot.chips;
  setLang(snapshot.settings.lang);
  localize(document);
  await listen<BarSettings>("settings", (event) => applyLanguage(event.payload.lang));
  await listen<MediaDetails | null>("media-details", (event) => {
    if (kind === "media") renderMedia(event.payload);
  });
  volumeInput.addEventListener("input", () => setVolume(Number(volumeInput.value)));
  volumeInput.addEventListener(
    "wheel",
    (event) => {
      event.preventDefault();
      setVolume(Number(volumeInput.value) + (event.deltaY < 0 ? 5 : -5));
    },
    { passive: false },
  );
  mediaView.querySelectorAll<HTMLButtonElement>(".ctl").forEach((button) =>
    button.addEventListener("click", () => invoke("media_control", { action: button.dataset.action })),
  );
  await listen<TopProcesses>("processes", (event) => {
    if (kind === "system") renderSystem(event.payload);
  });
  await listen<PanelKind>("panel-kind", (event) => show(event.payload));
  await listen("panel-hidden", () => {
    kind = null;
    selected = null;
  });
  applyAccent(document.documentElement, snapshot.settings.accent);
  await listen<Config>("config", (event) => {
    config = event.payload;
    applyAccent(document.documentElement, config.accent);
    if (kind === "settings") renderSettings();
  });
  version = await getVersion();
  await listen<Chip[]>("orca", (event) => {
    chips = event.payload;
    if (kind === "orca") renderOrca();
  });
  await listen<number>("tray", () => {
    if (kind === "tray") renderTray();
  });
  await listen<VibranceStatus>("vibrance", (event) => {
    if (kind === "vibrance") vibrance.update(event.payload);
  });
  await getCurrentWindow().onFocusChanged(({ payload: focused }) => {
    if (!focused && !trayDragging && !vibrance.busy) closePanel();
  });
  document.addEventListener("contextmenu", (event) => event.preventDefault());
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape") closePanel();
  });
  setInterval(() => {
    if (kind === "orca") renderOrca();
  }, 30_000);
  const initial = await invoke<PanelKind | null>("panel_kind");
  if (initial) show(initial);
}

start();
