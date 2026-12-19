import { afterEach, describe, expect, it } from "vitest";
import { setLang } from "./i18n";
import { applyAccent, applySpectrum, toggleSource, toggleWidget, widgetOn, hexToHue, hueToHex, formatDuration, renderMic, renderObs, updateTooltip } from "./render";

describe("applyAccent", () => {
  it("sets the css variable", () => {
    const root = document.createElement("div");
    applyAccent(root, "roxo");
    expect(root.style.getPropertyValue("--accent")).toBe("#a78bfa");
  });

  it("falls back to padrão for unknown names", () => {
    const root = document.createElement("div");
    applyAccent(root, "chartreuse");
    expect(root.style.getPropertyValue("--accent")).toBe("#4c8dff");
  });

  it("padrão keeps the old look: dim white bar, blue panel, neutral surface", () => {
    const root = document.createElement("div");
    applyAccent(root, "padrao");
    expect(root.style.getPropertyValue("--accent")).toBe("#4c8dff");
    expect(root.style.getPropertyValue("--accent-bar")).toBe("rgba(232, 236, 245, 0.7)");
    expect(root.style.getPropertyValue("--tint")).toBe("#808080");
  });

  it("a color paints the bar too and tints the surface", () => {
    const root = document.createElement("div");
    applyAccent(root, "padrao");
    applyAccent(root, "verde");
    expect(root.style.getPropertyValue("--accent-bar")).toBe("#3ccf7a");
    expect(root.style.getPropertyValue("--tint")).toBe("");
  });
});

describe("renderMic", () => {
  function mic() {
    const el = document.createElement("button");
    el.hidden = true;
    return el;
  }

  it("hides without a device", () => {
    const el = mic();
    renderMic(el, null);
    expect(el.hidden).toBe(true);
  });

  it("marks muted", () => {
    const el = mic();
    renderMic(el, true);
    expect(el.hidden).toBe(false);
    expect(el.classList.contains("muted")).toBe(true);
    expect(el.title).toBe("Microfone mutado. Clique pra desmutar.");
  });

  it("shows live", () => {
    const el = mic();
    renderMic(el, true);
    renderMic(el, false);
    expect(el.classList.contains("muted")).toBe(false);
    expect(el.title).toBe("Microfone ligado. Clique pra mutar.");
  });
});

describe("updateTooltip", () => {
  it("keeps one line without notes", () => {
    expect(updateTooltip("0.4.0", null)).toBe("Versão 0.4.0 disponível. Clique pra atualizar agora.");
    expect(updateTooltip("0.4.0", "  \n ")).toBe("Versão 0.4.0 disponível. Clique pra atualizar agora.");
  });

  it("lists the changelog", () => {
    expect(updateTooltip("0.4.0", "- Mic na barra\n- Cor de destaque\n")).toBe(
      "Versão 0.4.0 disponível\n\n• Mic na barra\n• Cor de destaque\n\nClique pra atualizar agora.",
    );
  });
});

describe("updateTooltip release body", () => {
  it("keeps only the items and drops markdown", () => {
    const body = "- O menu abre acima: o **Sair** aparece.\n- Painel rápido.\n\nInstale o setup abaixo. Quem já tem a 0.2.0 recebe sozinho.";
    expect(updateTooltip("0.3.3", body)).toBe("Versão 0.3.3 disponível\n\n• O menu abre acima: o Sair aparece.\n• Painel rápido.\n\nClique pra atualizar agora.");
  });
});

describe("formatDuration", () => {
  it("formats minutes and hours", () => {
    expect(formatDuration(0)).toBe("0:00");
    expect(formatDuration(754_000)).toBe("12:34");
    expect(formatDuration(3_723_000)).toBe("1:02:03");
  });
});

describe("renderObs", () => {
  function obs() {
    const el = document.createElement("div");
    el.innerHTML = `<span class="obs-text"></span>`;
    el.hidden = true;
    return el;
  }
  const idle = { connected: true, recording: false, recordMs: 0, streaming: false, streamMs: 0 };

  it("hides when OBS is closed", () => {
    const el = obs();
    renderObs(el, null);
    expect(el.hidden).toBe(true);
  });

  it("hints when the websocket is off", () => {
    const el = obs();
    renderObs(el, { ...idle, connected: false });
    expect(el.hidden).toBe(false);
    expect(el.textContent).toBe("OBS");
    expect(el.querySelectorAll(".obs-dot").length).toBe(1);
    expect(el.classList.contains("live")).toBe(false);
    expect(el.title).toContain("Ligue o servidor WebSocket no OBS");
  });

  it("shows idle", () => {
    const el = obs();
    renderObs(el, idle);
    expect(el.textContent).toBe("OBS");
    expect(el.title).toBe("OBS aberto. Clique pra abrir.");
  });

  it("shows recording time", () => {
    const el = obs();
    renderObs(el, { ...idle, recording: true, recordMs: 754_000 });
    expect(el.textContent).toBe("REC 12:34");
    expect(el.querySelectorAll(".obs-dot.on").length).toBe(1);
    expect(el.classList.contains("live")).toBe(true);
  });

  it("puts live before rec", () => {
    const el = obs();
    renderObs(el, { ...idle, recording: true, recordMs: 754_000, streaming: true, streamMs: 3_723_000 });
    expect(el.textContent).toBe("LIVE 1:02:03REC 12:34");
    expect(el.querySelectorAll(".obs-dot.on").length).toBe(2);
    expect(el.querySelector(".obs-part")!.textContent).toBe("LIVE 1:02:03");
  });
});

describe("custom accent", () => {
  it("applies a hex color as is", () => {
    const root = document.createElement("div");
    applyAccent(root, "#ff8800");
    expect(root.style.getPropertyValue("--accent")).toBe("#ff8800");
  });

  it("turns a hue into a bright hex", () => {
    expect(hueToHex(0)).toBe("#f25a5a");
    expect(hueToHex(120)).toBe("#5af25a");
    expect(hexToHue("#5af25a")).toBe(120);
  });
});

describe("toggleWidget", () => {
  const show = { chats: true, orca: true, t3: false, screen: true, system: true, gpu: true, network: true, media: true, mic: true, obs: true, tray: true, vibrance: true };

  it("flips one widget", () => {
    expect(toggleWidget(show, "gpu").gpu).toBe(false);
    expect(show.gpu).toBe(true);
  });

  it("hides chats and keeps the chosen sources", () => {
    const off = toggleWidget(show, "orca");
    expect(off.chats).toBe(false);
    expect([off.orca, off.t3]).toEqual([true, false]);
    const on = toggleWidget(off, "orca");
    expect(on.chats).toBe(true);
    expect([on.orca, on.t3]).toEqual([true, false]);
  });

  it("turns both sources on when chats come back with none chosen", () => {
    const on = toggleWidget({ ...show, chats: false, orca: false, t3: false }, "orca");
    expect([on.chats, on.orca, on.t3]).toEqual([true, true, true]);
  });

  it("reads chats as on only while shown with a source", () => {
    expect(widgetOn(show, "orca")).toBe(true);
    expect(widgetOn({ ...show, orca: false }, "orca")).toBe(false);
    expect(widgetOn({ ...show, chats: false }, "orca")).toBe(false);
  });
});

describe("toggleSource", () => {
  const show = { chats: true, orca: true, t3: false, screen: true, system: true, gpu: true, network: true, media: true, mic: true, obs: true, tray: true, vibrance: true };

  it("flips one source alone", () => {
    const next = toggleSource(show, "t3");
    expect([next.orca, next.t3]).toEqual([true, true]);
    expect(toggleSource(show, "orca").orca).toBe(false);
  });

  it("brings chats back when a source turns on", () => {
    const next = toggleSource({ ...show, chats: false }, "t3");
    expect(next.chats).toBe(true);
    expect(toggleSource({ ...show, chats: false }, "orca").chats).toBe(false);
  });
});

describe("updateTooltip long changelog", () => {
  it("caps the list and keeps the call to action", () => {
    const body = Array.from({ length: 9 }, (_, i) => `- Item ${i + 1}`).join("\n");
    const tip = updateTooltip("0.5.0", body);
    expect(tip.split("\n").filter((line) => line.startsWith("• "))).toHaveLength(5);
    expect(tip).toContain("…e mais 4");
    expect(tip.endsWith("Clique pra atualizar agora.")).toBe(true);
  });
});

describe("renderObs issues", () => {
  const base = { connected: false, recording: false, recordMs: 0, streaming: false, streamMs: 0 };
  function obs() {
    const el = document.createElement("div");
    el.hidden = true;
    return el;
  }

  it("explains a wrong password", () => {
    const el = obs();
    renderObs(el, { ...base, issue: "wrongPassword" });
    expect(el.title).toContain("recusou a senha");
  });

  it("says it is connecting while OBS starts", () => {
    const el = obs();
    renderObs(el, { ...base, issue: "unreachable" });
    expect(el.title).toBe("Conectando ao OBS…");
  });

  it("asks to turn the server on", () => {
    const el = obs();
    renderObs(el, { ...base, issue: "serverOff" });
    expect(el.title).toContain("Ligue o servidor WebSocket no OBS");
  });
});

describe("applySpectrum", () => {
  function media() {
    const el = document.createElement("div");
    el.innerHTML = '<svg class="note"></svg><span class="eq" hidden><i></i><i></i><i></i><i></i><i></i></span>';
    return el;
  }

  it("swaps the note for moving bars while music plays", () => {
    const el = media();
    applySpectrum(el, [0.9, 0.5, 0.3, 0.1, 0], true, true);
    expect(el.querySelector<HTMLElement>(".eq")!.hidden).toBe(false);
    expect(el.querySelector<SVGElement>(".note")!.style.display).toBe("none");
    expect(el.querySelectorAll<HTMLElement>(".eq i")[0].style.transform).toBe("scaleY(0.9)");
    expect(el.querySelectorAll<HTMLElement>(".eq i")[4].style.transform).toBe("scaleY(0.15)");
  });

  it("keeps the note when paused, silent or switched off", () => {
    for (const [values, playing, enabled] of [[[0.9, 0, 0, 0, 0], false, true], [[0, 0, 0, 0, 0], true, true], [[0.9, 0, 0, 0, 0], true, false]] as const) {
      const el = media();
      applySpectrum(el, [...values], playing, enabled);
      expect(el.querySelector<HTMLElement>(".eq")!.hidden).toBe(true);
      expect(el.querySelector<SVGElement>(".note")!.style.display).toBe("");
    }
  });
});

describe("English widgets", () => {
  afterEach(() => {
    setLang("pt");
  });

  it("tooltips follow a language change on the next render", () => {
    const el = document.createElement("button");
    renderMic(el, true);
    expect(el.title).toBe("Microfone mutado. Clique pra desmutar.");
    setLang("en");
    renderMic(el, true);
    expect(el.title).toBe("Microphone muted. Click to unmute.");
    expect(el.getAttribute("aria-label")).toBe("Microphone muted. Click to unmute.");
    renderMic(el, false);
    expect(el.title).toBe("Microphone on. Click to mute.");
  });

  it("update tooltip", () => {
    setLang("en");
    expect(updateTooltip("0.4.0", null)).toBe("Version 0.4.0 is available. Click to update now.");
    expect(updateTooltip("0.4.0", "- a\n- b\n- c\n- d\n- e\n- f\n- g")).toBe("Version 0.4.0 is available\n\n• a\n• b\n• c\n• d\n• e\n…and 2 more\n\nClick to update now.");
  });

  it("OBS tooltips", () => {
    setLang("en");
    const idle = { connected: true, recording: false, recordMs: 0, streaming: false, streamMs: 0 };
    const el = document.createElement("div");
    renderObs(el, idle);
    expect(el.title).toBe("OBS is open. Click to bring it up.");
    renderObs(el, { ...idle, recording: true, recordMs: 65_000 });
    expect(el.title).toBe("Click to open OBS.");
    expect(el.textContent).toBe("REC 1:05");
    renderObs(el, { ...idle, connected: false });
    expect(el.title).toContain("Turn on the WebSocket server in OBS");
    renderObs(el, { ...idle, connected: false, issue: "wrongPassword" });
    expect(el.title).toContain("OBS rejected the WebSocket password");
  });
});
