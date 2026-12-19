import type { Parts } from "./parts";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ISLAND_HOLD_MS, Island, islandPlayer, islandSlot } from "./island";
import { renderTrayCount } from "./tray";
import { type VibranceStatus, renderVibrance } from "./vibrance";
import { localize, setLang, texts } from "./i18n";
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
  vibrance: VibranceStatus;
}

const root = document.getElementById("widgets")!;
const orcaEl = document.getElementById("orca")!;
const screenEl = document.getElementById("screen")!;
const mediaEl = document.getElementById("media")!;
const micEl = document.getElementById("mic")!;
const trayEl = document.getElementById("tray")!;
const obsEl = document.getElementById("obs")!;
const vibranceEl = document.getElementById("vibrance")!;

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
let parts: Parts = {};
let stats: SystemStats | null = null;
let mic: boolean | null = null;
let trayCount = 0;
let obs: ObsStatus | null = null;
let vibrance: VibranceStatus = { on: false, playing: null, name: null, otherApp: false, refused: false };
let screen: ScreenStatus | null = null;
let offer: UpdateOffer | null = null;
let installing: string | null = null;

function togglePanel(kind: "orca" | "system" | "media" | "tray" | "vibrance", anchor: HTMLElement) {
  invoke("toggle_panel", { kind, anchorX: anchor.getBoundingClientRect().left });
}

function fit() {
  applyFit(root);
}

function showChips(next: Chip[]) {
  chips = next;
  renderOrca(orcaEl, chips, Date.now(), parts);
  fit();
}

function showStats(next: SystemStats) {
  stats = next;
  renderSystem(root, stats, parts);
  fit();
}

function renderUpdate() {
  updateEl.hidden = offer === null && installing === null;
  updateEl.disabled = installing !== null;
  if (installing !== null) {
    updateEl.textContent = texts().updating;
    updateEl.title = texts().installingVersion(installing);
  } else {
    updateEl.textContent = texts().update;
    if (offer) updateEl.title = updateTooltip(offer.version, offer.notes);
  }
}

function showUpdate(next: UpdateOffer | null) {
  offer = next;
  installing = null;
  renderUpdate();
  fit();
}

function showInstalling(version: string) {
  installing = version;
  renderUpdate();
  fit();
}

function showMic(next: boolean | null) {
  mic = next;
  renderMic(micEl, mic);
  fit();
}

function showObs(next: ObsStatus | null) {
  obs = next;
  renderObs(obsEl, obs, parts);
  fit();
}

function showVibrance(next: VibranceStatus) {
  vibrance = next;
  renderVibrance(vibranceEl, vibrance);
}

function showScreen(next: ScreenStatus) {
  screen = next;
  renderScreen(screenEl, screen);
  fit();
}

let spectrum: number[] = [0, 0, 0, 0, 0];
let mediaPlaying = false;
let visualizer = true;

function showSpectrum() {
  applySpectrum(mediaEl, spectrum, mediaPlaying, visualizer);
}

function showSettings(settings: BarSettings) {
  parts = settings.parts ?? {};
  visualizer = settings.visualizer;
  setLang(settings.lang);
  localize(document);
  showSpectrum();
  applySettings(root, settings);
  renderUpdate();
  renderMic(micEl, mic);
  renderObs(obsEl, obs, parts);
  renderTrayCount(trayEl, trayCount);
  renderVibrance(vibranceEl, vibrance);
  if (screen) renderScreen(screenEl, screen);
  if (stats) renderSystem(root, stats, parts);
  renderOrca(orcaEl, chips, Date.now(), parts);
  fit();
}

async function start() {
  const snapshot = await invoke<Snapshot>("snapshot");
  showSettings(snapshot.settings);
  if (snapshot.system) showStats(snapshot.system);
  showScreen(snapshot.screen);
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
  showMic(snapshot.mic);
  showObs(snapshot.obs);
  await listen<ObsStatus | null>("obs", (e) => showObs(e.payload));
  obsEl.addEventListener("click", () => invoke("focus_obs"));
  await listen<boolean | null>("mic", (e) => showMic(e.payload));
  micEl.addEventListener("click", () =>
    invoke<boolean | null>("toggle_mic").then((muted) => {
      if (muted !== null) showMic(muted);
    }),
  );
  showChips(demo ? demoChips() : snapshot.chips);
  const islandEl = document.getElementById("island")!;
  const island = islandPlayer(islandEl, () => togglePanel("orca", orcaEl));
  new MutationObserver(() => showChips(chips)).observe(islandEl, { attributes: true, attributeFilter: ["hidden"] });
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
  showVibrance(snapshot.vibrance);
  vibranceEl.addEventListener("click", () => togglePanel("vibrance", vibranceEl));
  await listen<VibranceStatus>("vibrance", (e) => showVibrance(e.payload));
  trayCount = snapshot.tray;
  renderTrayCount(trayEl, trayCount);
  trayEl.addEventListener("click", () => togglePanel("tray", trayEl));
  await listen<number>("tray", (e) => {
    trayCount = e.payload;
    renderTrayCount(trayEl, trayCount);
    fit();
  });
  await listen<boolean>("tray-drag", (e) => document.body.classList.toggle("dropping", e.payload));

  await listen<SystemStats>("system", (e) => showStats(e.payload));
  await listen<ScreenStatus>("screen", (e) => showScreen(e.payload));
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
