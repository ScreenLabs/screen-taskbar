import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ISLAND_HOLD_MS, Island, islandPlayer, islandSlot } from "./island";
import { renderTrayCount } from "./tray";
import { BarSettings, Chip, MediaInfo, ScreenStatus, SystemStats, applyFit, applySpectrum, applySettings, renderMedia, renderMic, ObsStatus, renderObs, UpdateOffer, updateTooltip, renderOrca, renderScreen, renderSystem } from "./render";

interface Snapshot {
  system: SystemStats | null;
  screen: ScreenStatus;
  chips: Chip[];
  media: MediaInfo | null;
  settings: BarSettings;
  update: UpdateOffer | null;
  mic: boolean | null;
  tray: number;
  obs: ObsStatus | null;
}

const root = document.getElementById("widgets")!;
const orcaEl = document.getElementById("orca")!;
const screenEl = document.getElementById("screen")!;
const mediaEl = document.getElementById("media")!;
const micEl = document.getElementById("mic")!;
const trayEl = document.getElementById("tray")!;
const obsEl = document.getElementById("obs")!;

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

const updateEl = document.getElementById("update") as HTMLButtonElement;
let chips: Chip[] = [];
let compact = false;
let stats: SystemStats | null = null;

function togglePanel(kind: "orca" | "system" | "media" | "tray", anchor: HTMLElement) {
  invoke("toggle_panel", { kind, anchorX: anchor.getBoundingClientRect().left });
}

function fit() {
  applyFit(root);
}

function showChips(next: Chip[]) {
  chips = next;
  renderOrca(orcaEl, chips, Date.now(), compact);
  fit();
}

function showStats(next: SystemStats) {
  stats = next;
  renderSystem(root, stats, compact);
  fit();
}

function showUpdate(offer: UpdateOffer | null) {
  updateEl.hidden = offer === null;
  updateEl.disabled = false;
  updateEl.textContent = "↑ Atualizar";
  if (offer) updateEl.title = updateTooltip(offer.version, offer.notes);
  fit();
}

function showInstalling(version: string) {
  updateEl.hidden = false;
  updateEl.disabled = true;
  updateEl.textContent = "Atualizando…";
  updateEl.title = `Instalando a versão ${version}`;
  fit();
}

let spectrum: number[] = [0, 0, 0, 0, 0];
let mediaPlaying = false;
let visualizer = true;

function showSpectrum() {
  applySpectrum(mediaEl, spectrum, mediaPlaying, visualizer);
}

function showSettings(settings: BarSettings) {
  compact = settings.compact;
  visualizer = settings.visualizer;
  showSpectrum();
  applySettings(root, settings);
  if (stats) renderSystem(root, stats, compact);
  renderOrca(orcaEl, chips, Date.now(), compact);
  fit();
}

async function start() {
  const snapshot = await invoke<Snapshot>("snapshot");
  showSettings(snapshot.settings);
  if (snapshot.system) showStats(snapshot.system);
  renderScreen(screenEl, snapshot.screen);
  showUpdate(snapshot.update);
  updateEl.addEventListener("click", () => invoke("install_update"));
  await listen<UpdateOffer | null>("update", (e) => showUpdate(e.payload));
  await listen<string>("update-installing", (e) => showInstalling(e.payload));
  renderMedia(mediaEl, snapshot.media);
  mediaPlaying = snapshot.media?.playing ?? false;
  await listen<number[]>("spectrum", (e) => {
    spectrum = e.payload;
    showSpectrum();
  });
  renderMic(micEl, snapshot.mic);
  renderObs(obsEl, snapshot.obs);
  await listen<ObsStatus | null>("obs", (e) => {
    renderObs(obsEl, e.payload);
    fit();
  });
  obsEl.addEventListener("click", () => invoke("focus_obs"));
  await listen<boolean | null>("mic", (e) => {
    renderMic(micEl, e.payload);
    fit();
  });
  micEl.addEventListener("click", () =>
    invoke<boolean | null>("toggle_mic").then((muted) => {
      if (muted !== null) renderMic(micEl, muted);
    }),
  );
  showChips(demo ? demoChips() : snapshot.chips);
  const island = islandPlayer(document.getElementById("island")!, () => togglePanel("orca", orcaEl));
  const flash = (el: HTMLElement) => {
    el.classList.remove("flash");
    void el.offsetWidth;
    el.classList.add("flash");
    window.setTimeout(() => el.classList.remove("flash"), ISLAND_HOLD_MS);
  };
  await listen<Island>("island", (e) => {
    const slot = islandSlot(e.payload.kind);
    if (slot === "chats") island.push(e.payload);
    else flash(slot === "obs" ? obsEl : updateEl);
  });
  renderTrayCount(trayEl, snapshot.tray);
  trayEl.addEventListener("click", () => togglePanel("tray", trayEl));
  await listen<number>("tray", (e) => {
    renderTrayCount(trayEl, e.payload);
    fit();
  });
  await listen<boolean>("tray-drag", (e) => document.body.classList.toggle("dropping", e.payload));

  await listen<SystemStats>("system", (e) => showStats(e.payload));
  await listen<ScreenStatus>("screen", (e) => {
    renderScreen(screenEl, e.payload);
    fit();
  });
  if (!demo)
    await listen<Chip[]>("orca", (e) => showChips(e.payload));
  setInterval(() => showChips(chips), 30_000);
  await listen<BarSettings>("settings", (e) => showSettings(e.payload));
  document.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    invoke("show_menu", { anchorX: e.clientX });
  });
  await listen<MediaInfo | null>("media", (e) => {
    renderMedia(mediaEl, e.payload);
    mediaPlaying = e.payload?.playing ?? false;
    showSpectrum();
    fit();
  });
  for (const target of [mediaEl.querySelector(".note")!, mediaEl.querySelector(".eq")!, document.getElementById("media-title")!])
    target.addEventListener("click", () => togglePanel("media", mediaEl));
  mediaEl.querySelectorAll<HTMLButtonElement>(".media-btn").forEach((button) =>
    button.addEventListener("click", () => invoke("media_control", { action: button.dataset.action })),
  );
  orcaEl.addEventListener("click", () => togglePanel("orca", orcaEl));
  const cpuEl = document.getElementById("cpu-meter")!;
  for (const meter of [cpuEl, document.getElementById("ram-meter")!])
    meter.addEventListener("click", () => togglePanel("system", cpuEl));
  for (const meter of [document.getElementById("gpu-meter")!, document.getElementById("net")!])
    meter.addEventListener("click", () => togglePanel("system", meter));
  window.addEventListener("resize", fit);
}

start();
