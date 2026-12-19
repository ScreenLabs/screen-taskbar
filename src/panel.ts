import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Chip, MediaDetails, OVERDUE_MS, ProcRow, TopProcesses, formatClock, formatMemory, panelSections, rowTime, sourceNames } from "./render";

type PanelKind = "orca" | "system" | "media";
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
}

const card = document.getElementById("card")!;
const orcaView = document.getElementById("orca-view")!;
const systemView = document.getElementById("system-view")!;
const mediaView = document.getElementById("media-view")!;
const art = document.getElementById("art") as HTMLImageElement;
let artKey = "";
const volumeRow = mediaView.querySelector<HTMLElement>(".media-volume")!;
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
  requestAnimationFrame(() => invoke("panel_height", { height: card.scrollHeight + card.offsetHeight - card.clientHeight }));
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
    hint.textContent = `Responda no ${sourceNames[chip.source]}`;
    row.box.append(hint);
    row.box.classList.remove("reply-box");
    return;
  }
  row.box.classList.add("reply-box");
  if (mode === "none") return;
  const input = el("input");
  input.placeholder = "Responder…";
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
      showStatus(status, "Enviado", "ok");
    })
    .catch((error) => showStatus(status, String(error), "err"))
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
  setText(row.title, chip.title);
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
      empty.textContent = "Nenhum chat ativo";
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
    loading.textContent = "Medindo…";
    systemView.replaceChildren(loading);
  } else {
    systemView.replaceChildren(
      ...processList("CPU", top.cpu, (row) => `${Math.round(row.cpuPercent)}%`),
      ...processList("Memória", top.memory, (row) => formatMemory(row.memoryMb)),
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

function show(next: PanelKind) {
  kind = next;
  orcaView.hidden = kind !== "orca";
  systemView.hidden = kind !== "system";
  mediaView.hidden = kind !== "media";
  if (kind === "orca") renderOrca();
  else if (kind === "system") renderSystem(null);
  else {
    mediaShape = "-";
    renderMedia(null);
  }
}

async function start() {
  const snapshot = await invoke<Snapshot>("snapshot");
  chips = snapshot.chips;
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
  await listen<Chip[]>("orca", (event) => {
    chips = event.payload;
    if (kind === "orca") renderOrca();
  });
  await getCurrentWindow().onFocusChanged(({ payload: focused }) => {
    if (!focused) closePanel();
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
