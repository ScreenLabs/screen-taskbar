import indexHtml from "../index.html?raw";
import { beforeAll, describe, expect, it, vi } from "vitest";

const tauri = vi.hoisted(() => ({
  handlers: new Map<string, (event: { payload: unknown }) => void>(),
  replies: {} as Record<string, () => unknown>,
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: async (command: string) => tauri.replies[command]?.() }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (name: string, handler: (event: { payload: unknown }) => void) => {
    tauri.handlers.set(name, handler);
    return () => {};
  },
}));

const show = { chats: true, orca: true, t3: true, screen: true, system: true, gpu: true, network: true, media: true, mic: true, obs: true };
const settings = { show, order: ["orca", "screen", "system", "gpu", "network", "media", "mic", "obs"], parts: {}, accent: "padrao", lang: "pt" };
const waiting = { source: "orca", id: "a", title: "Loja", state: "waiting", updatedAtMs: Date.now(), kind: "chat", repo: "", workspace: "", lastMessage: "", canReply: true, failed: false };

function text(id: string): string {
  return document.getElementById(id)!.textContent!.trim();
}

describe("bar window", () => {
  beforeAll(async () => {
    document.body.innerHTML = indexHtml.slice(indexHtml.indexOf("<body>") + 6, indexHtml.indexOf("</body>"));
    tauri.replies.snapshot = () => ({
      system: null,
      screen: { online: 1234, stale: false, favicon: null },
      chips: [waiting],
      media: null,
      settings,
      update: { version: "0.6.0", notes: null },
      mic: true,
      obs: { connected: true, recording: false, recordMs: 0, streaming: false, streamMs: 0 },
      vibrance: { on: true, playing: "jogo.exe", name: "Jogo", otherApp: false, refused: false },
    });
    await import("./main");
    await vi.waitFor(() => expect(tauri.handlers.has("media")).toBe(true));
  });

  it("starts in the language the native side resolved", () => {
    expect(text("update")).toBe("↑ Atualizar");
    expect(text("orca-waiting")).toBe("1 esperando você");
    expect(text("screen-online")).toBe("1.234");
    expect(document.getElementById("mic")!.title).toBe("Microfone mutado. Clique pra desmutar.");
  });

  it("re-words everything already on screen when the language changes", () => {
    tauri.handlers.get("settings")!({ payload: { ...settings, lang: "en" } });
    expect(text("update")).toBe("↑ Update");
    expect(document.getElementById("update")!.title).toBe("Version 0.6.0 is available. Click to update now.");
    expect(text("orca-waiting")).toBe("1 waiting for you");
    expect(text("screen-online")).toBe("1,234");
    expect(document.getElementById("mic")!.title).toBe("Microphone muted. Click to unmute.");
    expect(document.getElementById("obs")!.title).toBe("OBS is open. Click to bring it up.");
    expect(document.querySelector(".media-btn[data-action=next]")!.getAttribute("aria-label")).toBe("Next");
  });

  it("keeps an install in progress worded in the new language", () => {
    tauri.handlers.get("update-installing")!({ payload: "0.6.0" });
    expect(text("update")).toBe("Updating…");
    tauri.handlers.get("settings")!({ payload: { ...settings, lang: "pt" } });
    expect(text("update")).toBe("Atualizando…");
    expect(document.getElementById("update")!.title).toBe("Instalando a versão 0.6.0");
    expect((document.getElementById("update") as HTMLButtonElement).disabled).toBe(true);
  });

  it("hides the pieces the settings turn off", () => {
    tauri.handlers.get("settings")!({ payload: { ...settings, parts: { "screen.word": false, "orca.waiting.word": false } } });
    expect(document.getElementById("online-word")!.hasAttribute("data-part-off")).toBe(true);
    expect(text("orca-waiting")).toBe("1");
    tauri.handlers.get("settings")!({ payload: settings });
    expect(document.getElementById("online-word")!.hasAttribute("data-part-off")).toBe(false);
    expect(text("orca-waiting")).toBe("1 esperando você");
  });

  it("brings an emptied chats item back while a notice shows", async () => {
    tauri.handlers.get("settings")!({ payload: { ...settings, parts: { "orca.waiting": false } } });
    expect(document.getElementById("orca")!.hidden).toBe(true);
    tauri.handlers.get("island")!({ payload: { kind: "waiting", title: "Loja", body: "" } });
    await vi.waitFor(() => expect(document.getElementById("orca")!.hidden).toBe(false));
    tauri.handlers.get("settings")!({ payload: settings });
  });
});
