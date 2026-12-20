import panelHtml from "../panel.html?raw";
import { beforeAll, describe, expect, it, vi } from "vitest";

const tauri = vi.hoisted(() => ({
  handlers: new Map<string, (event: { payload: unknown }) => void>(),
  calls: [] as [string, Record<string, unknown> | undefined][],
  replies: {} as Record<string, (args?: Record<string, unknown>) => unknown>,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (command: string, args?: Record<string, unknown>) => {
    tauri.calls.push([command, args]);
    return tauri.replies[command]?.(args);
  },
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (name: string, handler: (event: { payload: unknown }) => void) => {
    tauri.handlers.set(name, handler);
    return () => {};
  },
}));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: async () => "0.5.2" }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ onFocusChanged: async () => () => {} }) }));

const show = { chats: true, orca: true, t3: true, screen: true, system: true, gpu: true, network: true, media: true, mic: true, obs: true };
const order = ["orca", "screen", "system", "gpu", "network", "media", "mic", "obs"];
const settings = { show, order, parts: {}, accent: "padrao", lang: "pt" };
const config = { show, order, monitors: "all", parts: {} as Record<string, boolean>, chat_colors: { waiting: "padrao", working: "padrao", done: "padrao" }, notify_waiting: true, notify_done: true, notify_sound: false, autostart: true, accent: "padrao", language: "auto" };

function languageGroup(): HTMLElement {
  const groups = Array.from(document.querySelectorAll<HTMLElement>("#settings-view [role=radiogroup].segment"));
  return groups[groups.length - 1];
}

function options(group: HTMLElement): [string, string | null][] {
  return Array.from(group.querySelectorAll("button"), (button) => [button.textContent ?? "", button.getAttribute("aria-checked")]);
}

function chipOf(widget: string): HTMLButtonElement {
  return document.querySelector<HTMLButtonElement>(`#settings-view .bar-chip[data-widget=${widget}]`)!;
}

function pieces(): HTMLButtonElement[] {
  return Array.from(document.querySelectorAll<HTMLButtonElement>("#settings-view .piece"));
}

function saves() {
  return tauri.calls.filter(([command]) => command === "set_settings");
}

function lastConfig(): typeof config {
  return saves().pop()![1]!.config as typeof config;
}

describe("settings panel", () => {
  beforeAll(async () => {
    document.body.innerHTML = panelHtml.slice(panelHtml.indexOf("<body>") + 6, panelHtml.indexOf("</body>"));
    tauri.replies.snapshot = () => ({ chips: [], settings });
    tauri.replies.panel_kind = () => "settings";
    tauri.replies.get_settings = () => config;
    tauri.replies.set_settings = (args) => args!.config;
    await import("./panel");
    await vi.waitFor(() => expect(tauri.calls.some(([command]) => command === "get_settings")).toBe(true));
    await vi.waitFor(() => expect(languageGroup()).toBeTruthy());
  });

  it("offers the language after the appearance group, automatic selected", () => {
    const heads = Array.from(document.querySelectorAll(".set-head"), (head) => head.textContent);
    expect(heads).toEqual(["Chats", "Monitores", "Aparência", "Idioma", "Avisos"]);
    expect(languageGroup().getAttribute("aria-label")).toBe("Idioma");
    expect(options(languageGroup())).toEqual([
      ["Automático", "true"],
      ["Português", "false"],
      ["English", "false"],
    ]);
  });

  it("saves the choice and turns English when the native side says so", async () => {
    languageGroup().querySelectorAll("button")[2].click();
    const saved = tauri.calls.filter(([command]) => command === "set_settings").pop()!;
    expect((saved[1]!.config as typeof config).language).toBe("en");
    tauri.handlers.get("settings")!({ payload: { ...settings, lang: "en" } });
    await vi.waitFor(() => expect(document.querySelector(".set-title span")!.textContent).toBe("Settings"));
    expect(Array.from(document.querySelectorAll(".set-head"), (head) => head.textContent)).toEqual(["Chats", "Monitors", "Appearance", "Language", "Notifications"]);
    expect(options(languageGroup())).toEqual([
      ["Automatic", "false"],
      ["Português", "false"],
      ["English", "true"],
    ]);
    expect(document.querySelector(".media-empty")!.textContent).toBe("Nothing playing");
    expect(document.getElementById("m-volume")!.getAttribute("aria-label")).toBe("Windows volume");
    expect(document.documentElement.lang).toBe("en-US");
  });

  it("goes back to Portuguese without reloading", async () => {
    tauri.handlers.get("settings")!({ payload: { ...settings, lang: "pt" } });
    await vi.waitFor(() => expect(document.querySelector(".set-title span")!.textContent).toBe("Configurações"));
    expect(document.querySelector(".media-empty")!.textContent).toBe("Nada tocando");
  });

  it("shows a hint until an item is picked, and no compact switch", async () => {
    await vi.waitFor(() => expect(document.querySelector("#settings-view .parts-hint")!.textContent).toBe("Clica num item pra escolher o que aparece nele."));
    expect(document.getElementById("settings-view")!.textContent).not.toContain("Modo compacto");
  });

  it("opens the Screen pieces when its chip is clicked, without hiding it", async () => {
    const before = saves().length;
    chipOf("screen").click();
    await vi.waitFor(() => expect(pieces().length).toBe(3));
    expect(pieces().map((piece) => piece.getAttribute("aria-pressed"))).toEqual(["true", "true", "true"]);
    expect(pieces()[1].disabled).toBe(true);
    expect(saves().length).toBe(before);
    expect(chipOf("screen").classList.contains("selected")).toBe(true);
  });

  it("turns the online word off", async () => {
    pieces()[2].click();
    expect(lastConfig().parts).toEqual({ "screen.word": false });
    await vi.waitFor(() => expect(pieces()[2].getAttribute("aria-pressed")).toBe("false"));
  });

  it("hides the item from its own switch", async () => {
    const toggle = document.querySelector<HTMLButtonElement>("#settings-view .parts-editor .switch")!;
    expect(toggle.getAttribute("aria-label")).toBe("Mostrar na barra");
    toggle.click();
    expect(lastConfig().show.screen).toBe(false);
  });

  it("locks RAM when CPU is off", async () => {
    chipOf("system").click();
    await vi.waitFor(() => expect(pieces().length).toBe(8));
    pieces()[0].click();
    await vi.waitFor(() => expect(pieces()[4].disabled).toBe(true));
    expect(pieces()[1].disabled).toBe(true);
  });

  it("picks a color for the working counter under Chats", async () => {
    chipOf("orca").click();
    await vi.waitFor(() => expect(document.querySelectorAll("#settings-view .chat-color").length).toBe(3));
    const rows = Array.from(document.querySelectorAll<HTMLElement>("#settings-view .chat-color"));
    expect(rows.map((row) => row.getAttribute("aria-label"))).toEqual(["Esperando você", "Rodando", "Terminou"]);
    expect(rows[1].querySelector("[aria-checked=true]")!.getAttribute("aria-label")).toBe("Padrão");
    rows[1].querySelector<HTMLButtonElement>("[aria-label=Verde]")!.click();
    expect(lastConfig().chat_colors).toEqual({ waiting: "padrao", working: "verde", done: "padrao" });
  });

  it("does not repeat the hint in the help line", () => {
    expect(document.querySelector("#settings-view .set-help")!.textContent).toBe("Arraste pra mudar a ordem");
  });

  it("marks the chosen chip as current instead of pressed", async () => {
    chipOf("screen").click();
    await vi.waitFor(() => expect(chipOf("screen").getAttribute("aria-current")).toBe("true"));
    expect(chipOf("screen").hasAttribute("aria-pressed")).toBe(false);
    expect(chipOf("system").hasAttribute("aria-current")).toBe(false);
  });

  it("shows a preview of the item as the bar draws it", async () => {
    chipOf("screen").click();
    await vi.waitFor(() => expect(document.querySelector("#settings-view .parts-preview")).toBeTruthy());
    const preview = document.querySelector("#settings-view .parts-preview")!.textContent;
    expect(preview).toBe(lastConfig().parts["screen.word"] === false ? "◉ 128" : "◉ 128 online");
  });

  it("keeps keyboard focus on the piece after toggling it", async () => {
    chipOf("screen").click();
    await vi.waitFor(() => expect(pieces().length).toBe(3));
    pieces()[0].focus();
    pieces()[0].click();
    await vi.waitFor(() => expect(pieces()[0].getAttribute("aria-pressed")).toBe("false"));
    expect(document.activeElement).toBe(pieces()[0]);
    pieces()[0].click();
  });

  it("switches RAM to a percentage from CPU e RAM", async () => {
    chipOf("system").click();
    await vi.waitFor(() => expect(document.querySelector("#settings-view .parts-editor .switch[aria-label='RAM em porcentagem']")).toBeTruthy());
    document.querySelector<HTMLButtonElement>("#settings-view .parts-editor .switch[aria-label='RAM em porcentagem']")!.click();
    expect(lastConfig().parts["ram.percent"]).toBe(true);
  });

  it("opens the settings fresh after the panel was hidden", async () => {
    chipOf("system").click();
    await vi.waitFor(() => expect(chipOf("system").getAttribute("aria-current")).toBe("true"));
    tauri.handlers.get("panel-hidden")!({ payload: null });
    tauri.handlers.get("panel-kind")!({ payload: "settings" });
    await vi.waitFor(() => expect(chipOf("system")).toBeTruthy());
    expect(document.querySelector("#settings-view .bar-chip[aria-current]")).toBeNull();
  });

  it("reports its height right away while the window is still hidden", () => {
    Object.defineProperty(document, "visibilityState", { value: "hidden", configurable: true });
    tauri.handlers.get("panel-hidden")!({ payload: null });
    tauri.calls.length = 0;
    tauri.handlers.get("panel-kind")!({ payload: "settings" });
    expect(tauri.calls.some(([command]) => command === "panel_height")).toBe(true);
    Object.defineProperty(document, "visibilityState", { value: "visible", configurable: true });
  });
});
