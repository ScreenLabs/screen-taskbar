import indexHtml from "../index.html?raw";
import panelHtml from "../panel.html?raw";
import { afterEach, describe, expect, it } from "vitest";
import { Lang, currentLang, formatNumber, languageNames, languageOptions, localize, replyError, setLang, tables, texts } from "./i18n";

afterEach(() => {
  setLang("pt");
});

describe("language", () => {
  it("starts in Portuguese and switches", () => {
    expect(texts().settings).toBe("Configurações");
    expect(setLang("en")).toBe(true);
    expect(setLang("en")).toBe(false);
    expect(texts().settings).toBe("Settings");
    expect(currentLang()).toBe("en");
  });

  it("unknown language falls back to English", () => {
    setLang("es");
    expect(currentLang()).toBe("en");
    setLang("pt");
    setLang(undefined);
    expect(currentLang()).toBe("en");
  });

  it("selector names are never translated", () => {
    expect(languageNames).toEqual({ pt: "Português", en: "English" });
  });

  it("the selector offers automatic first, then each language by its own name", () => {
    expect(languageOptions()).toEqual([
      ["auto", "Automático"],
      ["pt", "Português"],
      ["en", "English"],
    ]);
    setLang("en");
    expect(languageOptions()).toEqual([
      ["auto", "Automatic"],
      ["pt", "Português"],
      ["en", "English"],
    ]);
  });
});

describe("formatNumber", () => {
  it("follows the language", () => {
    expect(formatNumber(1.5, 1)).toBe("1,5");
    expect(formatNumber(2, 1)).toBe("2,0");
    expect(formatNumber(1234)).toBe("1.234");
    setLang("en");
    expect(formatNumber(1.5, 1)).toBe("1.5");
    expect(formatNumber(1234)).toBe("1,234");
  });
});

describe("replyError", () => {
  it("words known codes in the current language", () => {
    expect(replyError("orcaUnknownChat")).toBe("Chat não encontrado no Orca");
    setLang("en");
    expect(replyError("t3Closed")).toBe("Open T3 Code to reply");
  });

  it("never shows an unknown code", () => {
    setLang("en");
    expect(replyError("somethingNew")).toBe("Couldn't send");
    expect(replyError(undefined)).toBe("Couldn't send");
    expect(replyError("constructor")).toBe("Couldn't send");
    setLang("pt");
    expect(replyError({ code: 1 })).toBe("Não consegui enviar");
  });
});

describe("localize", () => {
  it("fills marked elements and leaves unknown keys alone", () => {
    document.body.innerHTML = `<div data-i18n="nothingPlaying"></div><button data-i18n-label="next" data-i18n-title="windowsVolume"></button><i data-i18n="nope">kept</i><b data-i18n="countDone">kept</b>`;
    setLang("en");
    localize(document);
    expect(document.querySelector("div")!.textContent).toBe("Nothing playing");
    expect(document.querySelector("button")!.getAttribute("aria-label")).toBe("Next");
    expect(document.querySelector("button")!.title).toBe("Windows volume");
    expect(document.querySelector("i")!.textContent).toBe("kept");
    expect(document.querySelector("b")!.textContent).toBe("kept");
    expect(document.documentElement.lang).toBe("en-US");
    setLang("pt");
    localize(document);
    expect(document.querySelector("div")!.textContent).toBe("Nada tocando");
    expect(document.documentElement.lang).toBe("pt-BR");
  });
});

describe("tables", () => {
  function shape(value: unknown): unknown {
    if (value === null || typeof value !== "object") return typeof value;
    return Object.fromEntries(
      Object.keys(value)
        .sort()
        .map((key) => [key, shape((value as Record<string, unknown>)[key])]),
    );
  }

  it("both tables have the same shape", () => {
    expect(shape(tables.en)).toEqual(shape(tables.pt));
  });

  function marks(html: string): string[] {
    return Array.from(new Set(Array.from(html.matchAll(/data-i18n(?:-title|-label)?="([^"]+)"/g), (match) => match[1]))).sort();
  }

  it("the bar page marks its static texts", () => {
    expect(marks(indexHtml)).toEqual(["next", "playPause", "previous"]);
  });

  it("the panel page marks its static texts", () => {
    expect(marks(panelHtml)).toEqual(["next", "nothingPlaying", "playPause", "previous", "windowsVolume", "windowsVolumeHint"]);
  });

  it("every key used in the HTML files is a string in both tables", () => {
    const keys = new Set<string>();
    for (const html of [indexHtml, panelHtml]) {
      for (const match of html.matchAll(/data-i18n(?:-title|-label)?="([^"]+)"/g)) keys.add(match[1]);
    }
    for (const lang of Object.keys(tables) as Lang[])
      for (const key of keys) expect(typeof (tables[lang] as unknown as Record<string, unknown>)[key], `${lang}.${key}`).toBe("string");
  });
});
