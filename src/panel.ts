import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Chip, OVERDUE_MS, panelSections, rowTime } from "./render";

type PanelKind = "orca" | "system";
type ReplyMode = "reply" | "hint" | "none";

interface Row {
  el: HTMLElement;
  dot: HTMLElement;
  title: HTMLElement;
  time: HTMLElement;
  meta: HTMLElement;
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

function createRow(id: string): Row {
  const row: Row = {
    el: el("div", "row"),
    dot: el("span", "dot"),
    title: el("span", "title"),
    time: el("span", "time"),
    meta: el("div", "meta"),
    msg: el("div", "msg"),
    box: el("div", "reply-box"),
    mode: null,
    input: null,
    status: null,
  };
  const body = el("div", "body");
  const head = el("div", "head");
  head.append(row.title, row.time);
  body.append(head, row.meta, row.msg, row.box);
  row.el.append(row.dot, body);
  row.el.addEventListener("click", (event) => {
    if ((event.target as HTMLElement).closest(".reply-box")) return;
    invoke("open_orca");
    closePanel();
  });
  rows.set(id, row);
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
    hint.textContent = "Responda no Orca";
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
    send(chip.id, input, status);
  });
  row.box.append(input, status);
  row.input = input;
  row.status = status;
}

function send(id: string, input: HTMLInputElement, status: HTMLElement) {
  input.disabled = true;
  status.hidden = true;
  invoke("reply", { id, text: input.value })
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
  row.dot.className = `dot ${chip.state}${overdue ? " overdue" : ""}`;
  setText(row.title, chip.title);
  setText(row.time, rowTime(chip, nowMs));
  row.time.classList.toggle("overdue", overdue);
  setText(row.meta, [chip.repo, chip.workspace].filter(Boolean).join(" · "));
  row.meta.hidden = !chip.repo && !chip.workspace;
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
  for (const chip of chips) updateRow(rows.get(chip.id) ?? createRow(chip.id), chip, nowMs);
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

function show(next: PanelKind) {
  kind = next;
  orcaView.hidden = kind !== "orca";
  systemView.hidden = kind !== "system";
  if (kind === "orca") renderOrca();
  else reportHeight();
}

async function start() {
  const snapshot = await invoke<Snapshot>("snapshot");
  chips = snapshot.chips;
  await listen<PanelKind>("panel-kind", (event) => show(event.payload));
  await listen<Chip[]>("orca", (event) => {
    chips = event.payload;
    if (kind === "orca") renderOrca();
  });
  await getCurrentWindow().onFocusChanged(({ payload: focused }) => {
    if (!focused) closePanel();
  });
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape") closePanel();
  });
  setInterval(() => {
    if (kind === "orca") renderOrca();
  }, 30_000);
}

start();
