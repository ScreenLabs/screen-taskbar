import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Chip, MediaInfo, ScreenStatus, Show, SystemStats, applyFit, applyShow, renderMedia, renderOrca, renderScreen, renderSystem } from "./render";

interface Snapshot {
  system: SystemStats | null;
  screen: ScreenStatus;
  chips: Chip[];
  media: MediaInfo | null;
  show: Show;
}

const root = document.getElementById("widgets")!;
const orcaEl = document.getElementById("orca")!;
const screenEl = document.getElementById("screen")!;
const mediaEl = document.getElementById("media")!;

function demoChips(): Chip[] {
  const states: Chip["state"][] = ["waiting", "waiting", "waiting", "working", "working", "working", "working", "working", "done", "done"];
  return states.map((state, i) => ({
    source: i % 2 ? "t3" : "orca",
    id: `demo-${i}`,
    title: `Chat de exemplo ${i + 1}`,
    state,
    updatedAtMs: Date.now() - i * 240_000,
    kind: "chat",
    repo: "meu-plugin",
    workspace: "main",
    lastMessage: "Mensagem de exemplo",
    canReply: state === "waiting",
    failed: false,
  }));
}

const demo = import.meta.env.DEV && new URLSearchParams(location.search).has("demo");

let chips: Chip[] = [];

function togglePanel(kind: "orca" | "system" | "media", anchor: HTMLElement) {
  invoke("toggle_panel", { kind, anchorX: anchor.getBoundingClientRect().left });
}

function fit() {
  applyFit(root);
}

function showChips(next: Chip[]) {
  chips = next;
  renderOrca(orcaEl, chips, Date.now());
  fit();
}

async function start() {
  const snapshot = await invoke<Snapshot>("snapshot");
  if (snapshot.system) renderSystem(root, snapshot.system);
  renderScreen(screenEl, snapshot.screen);
  applyShow(root, snapshot.show);
  renderMedia(mediaEl, snapshot.media);
  showChips(demo ? demoChips() : snapshot.chips);

  await listen<SystemStats>("system", (e) => renderSystem(root, e.payload));
  await listen<ScreenStatus>("screen", (e) => {
    renderScreen(screenEl, e.payload);
    fit();
  });
  if (!demo)
    await listen<Chip[]>("orca", (e) => showChips(e.payload));
  setInterval(() => showChips(chips), 30_000);
  await listen<Show>("settings", (e) => {
    applyShow(root, e.payload);
    fit();
  });
  document.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    invoke("show_menu");
  });
  await listen<MediaInfo | null>("media", (e) => {
    renderMedia(mediaEl, e.payload);
    fit();
  });
  for (const target of [mediaEl.querySelector(".note")!, document.getElementById("media-title")!])
    target.addEventListener("click", () => togglePanel("media", mediaEl));
  mediaEl.querySelectorAll<HTMLButtonElement>(".media-btn").forEach((button) =>
    button.addEventListener("click", () => invoke("media_control", { action: button.dataset.action })),
  );
  orcaEl.addEventListener("click", () => togglePanel("orca", orcaEl));
  const cpuEl = document.getElementById("cpu-meter")!;
  for (const meter of [cpuEl, document.getElementById("ram-meter")!])
    meter.addEventListener("click", () => togglePanel("system", cpuEl));
  window.addEventListener("resize", fit);
}

start();
