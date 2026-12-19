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
const settings = { show, order, compact: false, accent: "padrao", lang: "pt" };
const config = { show, order, monitors: "all", compact: false, notify_waiting: true, notify_done: true, notify_sound: false, autostart: true, accent: "padrao", language: "auto" };

function languageGroup(): HTMLElement {
  const groups = Array.from(document.querySelectorAll<HTMLElement>("#settings-view [role=radiogroup].segment"));
  return groups[groups.length - 1];
}

function options(group: HTMLElement): [string, string | null][] {
  return Array.from(group.querySelectorAll("button"), (button) => [button.textContent ?? "", button.getAttribute("aria-checked")]);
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
});
