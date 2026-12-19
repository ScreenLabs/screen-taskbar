import { afterEach, describe, expect, it } from "vitest";
import { setLang, tables } from "./i18n";
import { renderTrayCount, trayRow } from "./tray";
import { dropOrder } from "./render";

describe("renderTrayCount", () => {
  it("stays visible when empty and pluralizes the tooltip", () => {
    const el = document.createElement("button");
    el.innerHTML = '<span class="num"></span>';
    renderTrayCount(el, 0);
    expect([el.hidden, el.title, el.querySelector(".num")!.textContent]).toEqual([false, "Solte arquivos aqui pra guardar", ""]);
    renderTrayCount(el, 1);
    expect([el.hidden, el.title, el.querySelector(".num")!.textContent]).toEqual([false, "1 arquivo na bandeja", "1"]);
    renderTrayCount(el, 3);
    expect(el.title).toBe("3 arquivos na bandeja");
  });
});

describe("trayRow", () => {
  it("builds a row with name, folder and remove button", () => {
    const row = trayRow({ path: "C:\\a\\b.png", name: "b.png", folder: "C:\\a", isDir: false, kind: "image" });
    expect(row.querySelector(".tray-name")!.textContent).toBe("b.png");
    expect(row.querySelector(".tray-folder")!.textContent).toBe("C:\\a");
    expect(row.querySelector(".tray-remove")!.getAttribute("aria-label")).toBe("Tirar da bandeja");
    expect(row.dataset.path).toBe("C:\\a\\b.png");
  });
});

describe("dropOrder", () => {
  it("keeps the tray until almost everything else is gone", () => {
    expect(dropOrder.indexOf("#tray")).toBeGreaterThan(dropOrder.indexOf("#cpu-meter"));
  });

  it("keeps OBS on the bar until almost everything else is gone", () => {
    expect(dropOrder.indexOf("#obs")).toBeGreaterThan(dropOrder.indexOf("#cpu-meter"));
  });
});

describe("tray in English", () => {
  afterEach(() => {
    setLang("pt");
  });

  it("tooltip, remove button and the widget name follow the language", () => {
    setLang("en");
    const el = document.createElement("button");
    el.innerHTML = '<span class="num"></span>';
    renderTrayCount(el, 0);
    expect(el.title).toBe("Drop files here to keep them");
    renderTrayCount(el, 1);
    expect(el.title).toBe("1 file in the tray");
    renderTrayCount(el, 3);
    expect(el.title).toBe("3 files in the tray");
    const row = trayRow({ path: "C:\\a\\b.png", name: "b.png", folder: "C:\\a", isDir: false, kind: "image" });
    expect(row.querySelector(".tray-remove")!.getAttribute("aria-label")).toBe("Remove from the tray");
    expect([tables.en.widgets.tray, tables.en.chips.tray, tables.pt.widgets.tray]).toEqual(["Tray", "Tray", "Bandeja"]);
    expect(tables.en.visualizer).toBe("Bars that move with the music");
  });
});
