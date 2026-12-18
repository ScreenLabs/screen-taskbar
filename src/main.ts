import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Chip, ScreenStatus, SystemStats, applyFit, renderOrca, renderScreen, renderSystem } from "./render";

interface Snapshot {
  system: SystemStats | null;
  screen: ScreenStatus;
  chips: Chip[];
}

const root = document.getElementById("widgets")!;
const orcaEl = document.getElementById("orca")!;
const screenEl = document.getElementById("screen")!;

function demoChips(): Chip[] {
  const states: Chip["state"][] = ["waiting", "waiting", "waiting", "working", "working", "working", "working", "working", "done", "done"];
  return states.map((state, i) => ({ id: `demo-${i}`, title: `Chat de exemplo ${i + 1}`, state, updatedAtMs: i }));
}

const demo = import.meta.env.DEV && new URLSearchParams(location.search).has("demo");

function fit() {
  applyFit(root);
}

async function start() {
  const snapshot = await invoke<Snapshot>("snapshot");
  if (snapshot.system) renderSystem(root, snapshot.system);
  renderScreen(screenEl, snapshot.screen);
  renderOrca(orcaEl, demo ? demoChips() : snapshot.chips);
  fit();

  await listen<SystemStats>("system", (e) => renderSystem(root, e.payload));
  await listen<ScreenStatus>("screen", (e) => {
    renderScreen(screenEl, e.payload);
    fit();
  });
  if (!demo)
    await listen<Chip[]>("orca", (e) => {
      renderOrca(orcaEl, e.payload);
      fit();
    });
  orcaEl.addEventListener("click", () => invoke("open_orca"));
  window.addEventListener("resize", fit);
}

start();
