import { describe, expect, it } from "vitest";
import { canToggle, itemParts, partOn, togglePart } from "./parts";
import { setLang } from "./i18n";

describe("parts", () => {
  it("falls back to defaults", () => {
    expect(partOn({}, "cpu.icon")).toBe(false);
    expect(partOn({}, "screen.word")).toBe(true);
    expect(partOn({ "screen.word": false }, "screen.word")).toBe(false);
  });

  it("keeps CPU or RAM on", () => {
    expect(canToggle({ cpu: false }, "system", "ram")).toBe(false);
    expect(canToggle({}, "system", "ram")).toBe(true);
    expect(canToggle({ cpu: false }, "system", "cpu")).toBe(true);
  });

  it("locks a word whose counter is off", () => {
    expect(canToggle({ "orca.working": false }, "orca", "orca.working.word")).toBe(false);
  });

  it("refuses to turn off the last lit piece", () => {
    expect(canToggle({ "orca.waiting": false, "orca.working": false }, "orca", "orca.done")).toBe(false);
    expect(canToggle({ "obs.label": false }, "obs", "obs.time")).toBe(false);
    expect(canToggle({ "net.down": false }, "network", "net.up")).toBe(false);
  });

  it("always lets a piece come back on", () => {
    expect(canToggle({ "tray.count": false }, "tray", "tray.count")).toBe(true);
  });

  it("lets pieces go when a fixed one stays", () => {
    expect(canToggle({ "screen.icon": false }, "screen", "screen.word")).toBe(true);
    expect(canToggle({}, "tray", "tray.count")).toBe(true);
  });

  it("flips one piece", () => {
    expect(togglePart({}, "screen.word")).toEqual({ "screen.word": false });
    expect(togglePart({ "cpu.icon": true }, "cpu.icon")).toEqual({ "cpu.icon": false });
  });

  it("lists every piece once", () => {
    const ids = Object.values(itemParts)
      .flat()
      .map((spec) => spec.id)
      .filter((id) => id !== null);
    expect(new Set(ids).size).toBe(ids.length);
    expect(ids.length).toBe(26);
    expect(itemParts.mic).toEqual([]);
  });

  it("names pieces in both languages", () => {
    setLang("en");
    const english = itemParts.screen.map((spec) => spec.label());
    setLang("pt");
    const portuguese = itemParts.screen.map((spec) => spec.label());
    expect(english).not.toEqual(portuguese);
    expect(portuguese.every((label) => label.length > 0)).toBe(true);
  });
});
