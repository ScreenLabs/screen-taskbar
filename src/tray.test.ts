import { describe, expect, it } from "vitest";
import { renderTrayCount, trayRow } from "./tray";

describe("renderTrayCount", () => {
  it("hides the count when empty and pluralizes the tooltip", () => {
    const el = document.createElement("button");
    el.innerHTML = '<span class="num"></span>';
    renderTrayCount(el, 0);
    expect(el.hidden).toBe(true);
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
