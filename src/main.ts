import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { localize, setLang, texts } from "./i18n";
import { BarSettings, Chip, MediaInfo, ScreenStatus, SystemStats, applyFit, applySettings, renderMedia, renderMic, ObsStatus, renderObs, UpdateOffer, updateTooltip, renderOrca, renderScreen, renderSystem } from "./render";

interface Snapshot {
  system: SystemStats | null;
  screen: ScreenStatus;
  chips: Chip[];
  media: MediaInfo | null;
  settings: BarSettings;
  update: UpdateOffer | null;
  mic: boolean | null;
  obs: ObsStatus | null;
}

const root = document.getElementById("widgets")!;
const orcaEl = document.getElementById("orca")!;
const screenEl = document.getElementById("screen")!;
const mediaEl = document.getElementById("media")!;
const micEl = document.getElementById("mic")!;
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
let mic: boolean | null = null;
let obs: ObsStatus | null = null;
let screen: ScreenStatus | null = null;
let offer: UpdateOffer | null = null;
let installing: string | null = null;

function togglePanel(kind: "orca" | "system" | "media", anchor: HTMLElement) {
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
  renderObs(obsEl, obs);
  fit();
}

function showScreen(next: ScreenStatus) {
  screen = next;
  renderScreen(screenEl, screen);
  fit();
}

function showSettings(settings: BarSettings) {
  compact = settings.compact;
  setLang(settings.lang);
  localize(document);
  applySettings(root, settings);
  renderUpdate();
  renderMic(micEl, mic);
  renderObs(obsEl, obs);
  if (screen) renderScreen(screenEl, screen);
  if (stats) renderSystem(root, stats, compact);
  renderOrca(orcaEl, chips, Date.now(), compact);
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
  for (const meter of [document.getElementById("gpu-meter")!, document.getElementById("net")!])
    meter.addEventListener("click", () => togglePanel("system", meter));
  window.addEventListener("resize", fit);
}

start();
