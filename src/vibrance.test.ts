import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { setLang } from "./i18n";
import { type Candidate, type Color, type Offer, VibrancePanel, type VibranceStatus, type VibranceView, formatValue, renderVibrance } from "./vibrance";

const tauri = vi.hoisted(() => ({
  calls: [] as [string, Record<string, unknown>][],
  replies: {} as Record<string, (args: Record<string, unknown>) => unknown>,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (command: string, args: Record<string, unknown> = {}) => {
    tauri.calls.push([command, args]);
    return tauri.replies[command]?.(args) ?? null;
  },
}));

const untouched: Color = { vibrance: 50, brightness: 50, contrast: 50, gamma: 100 };
const idle: VibranceStatus = { on: true, playing: null, name: null, otherApp: false, refused: false };
let stored: VibranceView;
let view: HTMLElement;
let panel: VibrancePanel;

type Change = { kind: string; on?: boolean; exe?: string; name?: string; icon?: string | null; color?: Color };

function apply(change: Change): VibranceView {
  const games = stored.settings.games;
  if (change.kind === "enable") stored = { ...stored, settings: { enabled: change.on!, games }, status: { ...stored.status, on: change.on! } };
  if (change.kind === "paint") stored = { ...stored, settings: { ...stored.settings, games: games.map((game) => (game.exe === change.exe ? { ...game, color: change.color! } : game)) } };
  if (change.kind === "add" || change.kind === "import") {
    const exe = change.exe === "valorant.exe" ? "VALORANT-Win64-Shipping.exe" : change.exe!;
    const game = { name: change.name!, exe, icon: change.icon ?? null, color: change.color ?? untouched };
    stored = { ...stored, settings: { ...stored.settings, games: [...games.filter((other) => other.exe !== exe), game] } };
  }
  if (change.kind === "remove") stored = { ...stored, settings: { ...stored.settings, games: games.filter((game) => game.exe !== change.exe) } };
  return structuredClone(stored);
}

function changes(): Change[] {
  return tauri.calls.filter(([command]) => command === "vibrance_change").map(([, args]) => args.change as Change);
}

function button(label: string): HTMLButtonElement {
  const found = Array.from(view.querySelectorAll("button")).find((candidate) => candidate.textContent === label || candidate.getAttribute("aria-label") === label);
  if (!found) throw new Error(`no button "${label}" in: ${view.textContent}`);
  return found;
}

function slider(label: string): HTMLInputElement {
  return view.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`)!;
}

function slide(input: HTMLInputElement, value: number) {
  input.value = String(value);
  input.dispatchEvent(new Event("input"));
}

const settle = () => new Promise((resolve) => setTimeout(resolve));

beforeEach(async () => {
  localStorage.clear();
  tauri.calls.length = 0;
  tauri.replies = { vibrance_view: () => structuredClone(stored), vibrance_change: (args) => apply(args.change as Change), vibrance_share: () => true };
  stored = {
    settings: { enabled: true, games: [{ name: "VALORANT", exe: "VALORANT-Win64-Shipping.exe", icon: null, color: { vibrance: 86, brightness: 57, contrast: 64, gamma: 102 } }] },
    status: idle,
    gpu: "RTX 4060",
    digital: true,
  };
  view = document.createElement("div");
  document.body.replaceChildren(view);
  panel = new VibrancePanel(view, () => {});
  await panel.open();
});

afterEach(() => {
  setLang("pt");
});

describe("the bar button", () => {
  const bar = (status: Partial<VibranceStatus>) => {
    const el = document.createElement("button");
    renderVibrance(el, { ...idle, ...status });
    return [el.className, el.title];
  };

  it("tells off, on, playing and paused apart", () => {
    expect(bar({ on: false })).toEqual(["", "Vibrance desligado"]);
    expect(bar({})).toEqual(["on", "Vibrance ligado"]);
    expect(bar({ playing: "a.exe", name: "Jogo" })).toEqual(["on playing", "Vibrance: Jogo na tela"]);
    expect(bar({ otherApp: true })).toEqual(["", "Vibrance pausado: o app Vibrance está aberto"]);
    expect(bar({ on: false, otherApp: true })).toEqual(["", "Vibrance desligado"]);
  });
});

describe("formatValue", () => {
  it("shows gamma the way the NVIDIA panel does", () => {
    expect(formatValue("gamma", 102)).toBe("1,02");
    expect(formatValue("contrast", 64)).toBe("64%");
  });
});

describe("the panel", () => {
  it("starts with the cards closed and the GPU in the footer", () => {
    expect(view.querySelector(".vib-name")!.textContent).toBe("VALORANT");
    expect(view.querySelector(".vib-detail")!.textContent).toBe("Vibração 86% · Contraste 64%");
    expect(view.querySelector(".vib-letter")!.textContent).toBe("V");
    expect(view.querySelectorAll("input").length).toBe(0);
    expect(view.querySelector(".vib-footer")!.textContent).toBe("RTX 4060 conectada");
  });

  it("turns on and off", async () => {
    button("Vibrance").click();
    await settle();
    expect(changes()).toEqual([{ kind: "enable", on: false }]);
    expect(view.querySelector(".vib-state")!.textContent).toBe("Desligado");
  });

  it("previews while dragging and saves once on release", async () => {
    button("Ajustar VALORANT").click();
    const input = slider("Vibração digital");
    expect([input.min, input.max, input.value]).toEqual(["0", "100", "86"]);
    slide(input, 70);
    slide(input, 72);
    expect(tauri.calls.filter(([command]) => command === "vibrance_preview").map(([, args]) => (args.color as Color).vibrance)).toEqual([70, 72]);
    expect(changes()).toEqual([]);
    expect(view.querySelector(".vib-detail")!.textContent).toBe("Vibração 72% · Contraste 64%");
    input.dispatchEvent(new Event("pointerup"));
    input.dispatchEvent(new Event("change"));
    await settle();
    expect(changes()).toEqual([{ kind: "paint", exe: "VALORANT-Win64-Shipping.exe", color: { vibrance: 72, brightness: 57, contrast: 64, gamma: 102 } }]);
    expect(slider("Vibração digital")).toBe(input);
    expect(view.querySelector(".vib-value")!.textContent).toBe("72%");
  });

  it("keeps every slider's value when they are moved one after the other", async () => {
    button("Ajustar VALORANT").click();
    for (const [label, value] of [["Vibração digital", 60], ["Brilho", 51], ["Gama", 110]] as const) {
      slide(slider(label), value);
      slider(label).dispatchEvent(new Event("change"));
      await settle();
    }
    expect(stored.settings.games[0].color).toEqual({ vibrance: 60, brightness: 51, contrast: 64, gamma: 110 });
    button("Fechar ajustes de VALORANT").click();
    expect(view.querySelector(".vib-detail")!.textContent).toBe("Vibração 60% · Contraste 64%");
  });

  it("does not rebuild the slider under the mouse when the game comes and goes", async () => {
    button("Ajustar VALORANT").click();
    const input = slider("Gama");
    slide(input, 120);
    const playing = { ...idle, playing: "VALORANT-Win64-Shipping.exe", name: "VALORANT" };
    stored = { ...stored, status: playing };
    panel.update(playing);
    expect(slider("Gama")).toBe(input);
    input.dispatchEvent(new Event("change"));
    await settle();
    expect(view.querySelector(".vib-pill")!.textContent).toBe("Na tela");
  });

  it("double click and the wheel fine-tune", async () => {
    button("Ajustar VALORANT").click();
    slider("Contraste").dispatchEvent(new Event("dblclick"));
    await settle();
    slider("Brilho").dispatchEvent(Object.assign(new Event("wheel", { cancelable: true }), { deltaY: -100 }));
    await settle();
    expect(changes().map((change) => change.color)).toEqual([
      { vibrance: 86, brightness: 57, contrast: 50, gamma: 102 },
      { vibrance: 86, brightness: 58, contrast: 50, gamma: 102 },
    ]);
  });

  it("saves in the order things were moved", async () => {
    button("Ajustar VALORANT").click();
    let running = 0;
    tauri.replies.vibrance_change = async (args) => {
      expect(++running).toBe(1);
      await settle();
      running--;
      return apply(args.change as Change);
    };
    const notch = () => slider("Brilho").dispatchEvent(Object.assign(new Event("wheel", { cancelable: true }), { deltaY: 100 }));
    for (let i = 0; i < 3; i++) notch();
    await vi.waitFor(() => expect(stored.settings.games[0].color.brightness).toBe(54));
    expect(changes().map((change) => change.color!.brightness)).toEqual([56, 55, 54]);
  });

  it("suggestion and default fill every slider", async () => {
    button("Ajustar VALORANT").click();
    button("Usar sugestão").click();
    await settle();
    button("Padrão").click();
    await settle();
    expect(changes().map((change) => change.color)).toEqual([{ vibrance: 70, brightness: 52, contrast: 50, gamma: 102 }, untouched]);
    expect(slider("Vibração digital").value).toBe("50");
  });

  it("asks before removing", async () => {
    button("Ajustar VALORANT").click();
    button("Remover").click();
    expect(view.textContent).toContain("Remover este jogo?");
    expect(changes()).toEqual([]);
    button("Cancelar").click();
    button("Remover").click();
    button("Remover").click();
    await settle();
    expect(changes()).toEqual([{ kind: "remove", exe: "VALORANT-Win64-Shipping.exe" }]);
    expect(view.textContent).toContain("Nenhum jogo ainda. Adicione o primeiro!");
  });

  it("adds an open window, skipping what is already there", async () => {
    tauri.replies.vibrance_windows = (): Candidate[] => [
      { name: "VALORANT", exe: "valorant-win64-shipping.exe", icon: null },
      { name: "Minecraft 26.2", exe: "javaw.exe", icon: "data:image/png;base64,AA==" },
    ];
    button("+ Adicionar jogo").click();
    await settle();
    const rows = Array.from(view.querySelectorAll(".vib-candidate"));
    expect(rows.map((row) => row.textContent)).toEqual(["Minecraft 26.2javaw.exe"]);
    (rows[0] as HTMLButtonElement).click();
    await settle();
    expect(changes()).toEqual([{ kind: "add", name: "Minecraft 26.2", exe: "javaw.exe", icon: "data:image/png;base64,AA==" }]);
    expect(button("Fechar ajustes de Minecraft 26.2")).toBeTruthy();
    expect(view.querySelectorAll("input[type=range]").length).toBe(4);
  });

  it("says when a launcher was swapped for the game and stays open while choosing the file", async () => {
    stored = { ...stored, settings: { enabled: true, games: [] } };
    await panel.open();
    tauri.replies.vibrance_windows = () => [];
    let busy = false;
    tauri.replies.vibrance_pick = () => {
      busy = panel.busy;
      return { name: "valorant", exe: "valorant.exe", icon: null };
    };
    button("+ Adicionar jogo").click();
    await settle();
    expect(view.textContent).toContain("Nenhuma janela aberta agora");
    button("Procurar o .exe no PC").click();
    await settle();
    expect([busy, panel.busy]).toEqual([true, false]);
    expect(view.querySelector(".vib-footer")!.textContent).toBe("valorant.exe é o launcher, usei VALORANT-Win64-Shipping.exe");
  });

  it("offers a copied profile until it is dismissed", async () => {
    const offer: Offer = { name: "VALORANT", exe: "VALORANT-Win64-Shipping.exe", color: { vibrance: 80, brightness: 52, contrast: 50, gamma: 102 }, known: true };
    tauri.replies.vibrance_offer = () => offer;
    await panel.open();
    expect(Array.from(view.querySelectorAll(".vib-offer dd"), (value) => value.textContent)).toEqual(["80%", "52%", "50%", "1,02"]);
    button("Substituir perfil").click();
    await settle();
    expect(changes()).toEqual([{ kind: "import", name: offer.name, exe: offer.exe, color: offer.color }]);
    await panel.open();
    expect(view.querySelector(".vib-offer")).toBeNull();
    tauri.replies.vibrance_offer = () => ({ ...offer, exe: "novo.exe", known: false });
    await panel.open();
    expect(button("Importar perfil")).toBeTruthy();
    button("Dispensar").click();
    await panel.open();
    expect(view.querySelector(".vib-offer")).toBeNull();
  });

  it("shares, and does not offer the shared code back", async () => {
    button("Ajustar VALORANT").click();
    button("Compartilhar").click();
    await settle();
    expect(view.querySelector(".vib-footer")!.textContent).toBe("Código do VALORANT copiado! Manda pro seu amigo");
    const { name, exe, color } = stored.settings.games[0];
    tauri.replies.vibrance_offer = () => ({ name, exe, color, known: true });
    await panel.open();
    expect(view.querySelector(".vib-offer")).toBeNull();
  });

  it("explains when it cannot act", async () => {
    panel.update({ ...idle, otherApp: true });
    expect(view.querySelector(".vib-state")!.textContent).toBe("Pausado");
    expect(view.querySelector(".vib-notice")!.textContent).toBe("O app Vibrance está aberto e já cuida das cores. Feche ele pra usar por aqui.");
    panel.update({ ...idle, refused: true });
    expect(view.querySelector(".vib-notice")).toBeNull();
    expect(view.querySelector(".vib-footer")!.className).toBe("vib-footer bad");
    stored = { ...stored, digital: false, gpu: "Intel UHD" };
    await panel.open();
    expect(view.querySelector(".vib-footer")!.textContent).toBe("Intel UHD: sem vibração digital nesta tela, só brilho, contraste e gama");
  });

  it("speaks English too", () => {
    setLang("en");
    panel.render();
    button("Adjust VALORANT").click();
    expect(Array.from(view.querySelectorAll("input"), (input) => input.getAttribute("aria-label"))).toEqual(["Digital vibrance", "Brightness", "Contrast", "Gamma"]);
    expect(Array.from(view.querySelectorAll(".vib-value"), (value) => value.textContent)).toEqual(["86%", "57%", "64%", "1.02"]);
  });
});
