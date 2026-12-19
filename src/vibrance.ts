import { invoke } from "@tauri-apps/api/core";
import { formatNumber, texts } from "./i18n";

export interface Color {
  vibrance: number;
  brightness: number;
  contrast: number;
  gamma: number;
}

export interface Game {
  name: string;
  exe: string;
  icon: string | null;
  color: Color;
}

export interface VibranceStatus {
  on: boolean;
  playing: string | null;
  name: string | null;
  otherApp: boolean;
  refused: boolean;
}

export interface VibranceView {
  settings: { enabled: boolean; games: Game[] };
  status: VibranceStatus;
  gpu: string;
  digital: boolean;
}

export type Candidate = Pick<Game, "name" | "exe" | "icon">;

export type Offer = Pick<Game, "name" | "exe" | "color"> & { known: boolean };

type Change =
  | { kind: "enable"; on: boolean }
  | { kind: "paint"; exe: string; color: Color }
  | ({ kind: "add" } & Candidate)
  | { kind: "import"; name: string; exe: string; color: Color }
  | { kind: "remove"; exe: string };

const UNTOUCHED: Color = { vibrance: 50, brightness: 50, contrast: 50, gamma: 100 };
const SUGGESTED: Color = { vibrance: 70, brightness: 52, contrast: 50, gamma: 102 };
const PERCENT: [number, number] = [0, 100];
const RANGES: Record<keyof Color, [number, number]> = { vibrance: PERCENT, brightness: PERCENT, contrast: PERCENT, gamma: [30, 280] };
const KEYS = Object.keys(RANGES) as (keyof Color)[];
const DISMISSED = "vibrance-dismissed";

export const VIBRANCE_ICON = '<path d="M4 13V9M8 13V3M12 13V6"/>';

export function renderVibrance(button: HTMLElement, status: VibranceStatus) {
  const on = status.on && !status.otherApp;
  button.classList.toggle("on", on);
  button.classList.toggle("playing", on && status.playing !== null);
  const t = texts().vibrance;
  button.title = !status.on ? t.barOff : status.otherApp ? t.barPaused : status.name === null ? t.barOn : t.barPlaying(status.name);
  button.setAttribute("aria-label", button.title);
}

export function formatValue(key: keyof Color, value: number): string {
  return key === "gamma" ? formatNumber(value / 100, 2) : `${value}%`;
}

function node<K extends keyof HTMLElementTagNameMap>(tag: K, className: string, ...children: (Node | string)[]): HTMLElementTagNameMap[K] {
  const created = document.createElement(tag);
  if (className) created.className = className;
  created.append(...children);
  return created;
}

function button(className: string, label: string, click: () => void): HTMLButtonElement {
  const created = node("button", className, label);
  created.addEventListener("click", click);
  return created;
}

function symbol(className: string, paths: string): SVGSVGElement {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  if (className) svg.setAttribute("class", className);
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("aria-hidden", "true");
  svg.innerHTML = paths;
  return svg;
}

function picture(game: Pick<Game, "name" | "icon">): HTMLElement {
  if (!game.icon) return node("span", "vib-icon vib-letter", (game.name[0] ?? "?").toUpperCase());
  const image = node("img", "vib-icon");
  image.alt = "";
  image.src = game.icon;
  return image;
}

function same(a: string | null, b: string | null): boolean {
  return a?.toLowerCase() === b?.toLowerCase();
}

function offerKey({ name, exe, color }: Pick<Game, "name" | "exe" | "color">): string {
  return [exe.toLowerCase(), ...KEYS.map((key) => color[key]), name].join("/");
}

export class VibrancePanel {
  busy = false;
  private data: VibranceView | null = null;
  private candidates: Candidate[] | null = null;
  private offer: Offer | null = null;
  private expanded: string | null = null;
  private removing = false;
  private dragging = false;
  private stale = false;
  private note = "";
  private queue: Promise<unknown> = Promise.resolve();

  constructor(
    private readonly root: HTMLElement,
    private readonly resized: () => void,
  ) {}

  async open() {
    this.candidates = null;
    this.expanded = null;
    this.removing = false;
    this.dragging = false;
    this.note = "";
    const [data, offer] = await Promise.all([invoke<VibranceView>("vibrance_view"), invoke<Offer | null>("vibrance_offer")]);
    this.data = data;
    this.offer = offer && localStorage.getItem(DISMISSED) !== offerKey(offer) ? offer : null;
    this.render();
  }

  update(status: VibranceStatus) {
    if (!this.data) return;
    this.data.status = status;
    if (this.dragging) this.stale = true;
    else this.render();
  }

  render() {
    if (!this.data) return;
    this.stale = false;
    const focused = this.root.contains(document.activeElement) ? document.activeElement?.getAttribute("aria-label") : null;
    this.root.replaceChildren(...(this.candidates ? this.picker(this.candidates) : this.games(this.data)));
    if (focused) Array.from(this.root.querySelectorAll<HTMLElement>("[aria-label]")).find((el) => el.getAttribute("aria-label") === focused)?.focus();
    this.resized();
  }

  private change(change: Change): Promise<void> {
    const done = this.queue.then(async () => {
      this.data = await invoke<VibranceView>("vibrance_change", { change });
    });
    this.queue = done.catch(() => {});
    return done;
  }

  private async changeAndShow(change: Change) {
    await this.change(change);
    this.render();
  }

  private async paint(exe: string, color: Color) {
    const before = JSON.stringify(this.data?.status);
    await this.change({ kind: "paint", exe, color });
    if (!this.dragging && (this.stale || JSON.stringify(this.data?.status) !== before)) this.render();
  }

  private games(data: VibranceView): HTMLElement[] {
    const t = texts().vibrance;
    const { settings, status } = data;
    const state = !settings.enabled ? t.off : status.otherApp ? t.paused : t.on;
    const toggle = node("button", "switch", node("span", "knob"));
    toggle.setAttribute("role", "switch");
    toggle.setAttribute("aria-label", "Vibrance");
    toggle.setAttribute("aria-checked", String(settings.enabled));
    toggle.addEventListener("click", () => this.changeAndShow({ kind: "enable", on: !settings.enabled }));
    const mark = node("span", "vib-icon vib-mark", symbol("", VIBRANCE_ICON));
    const title = node("div", "vib-text", node("span", "vib-title", "Vibrance"), node("span", "vib-state", state));
    const blocks: HTMLElement[] = [node("div", "vib-head", mark, title, toggle)];
    if (status.otherApp) blocks.push(node("div", "vib-notice", t.otherApp));
    if (this.offer) blocks.push(this.offerCard(this.offer));
    if (settings.games.length === 0) blocks.push(node("div", "empty", t.noGames));
    blocks.push(...settings.games.map((game) => this.card(game, status)));
    return [...blocks, button("vib-add", t.add, () => this.choose()), this.footer(data)];
  }

  private footer({ status, gpu, digital }: VibranceView): HTMLElement {
    const t = texts().vibrance;
    const name = gpu || t.gpu;
    if (this.note) return node("div", "vib-footer", this.note);
    if (status.refused) return node("div", "vib-footer bad", t.refused);
    return digital ? node("div", "vib-footer good", t.connected(name)) : node("div", "vib-footer warn", t.noDigital(name));
  }

  private card(game: Game, status: VibranceStatus): HTMLElement {
    const t = texts().vibrance;
    const open = same(this.expanded, game.exe);
    const playing = same(status.playing, game.exe);
    const detail = node("span", "vib-detail");
    const describe = ({ vibrance, contrast }: Color) => {
      detail.textContent = open && playing ? t.tuning : t.summary(vibrance, contrast);
    };
    describe(game.color);
    const head = node("button", "vib-card-head", picture(game), node("span", "vib-text", node("span", "vib-name", game.name), detail));
    if (playing) head.append(node("span", "vib-pill", t.onScreen));
    head.append(symbol("vib-arrow", '<path d="M4 6l4 4 4-4"/>'));
    head.setAttribute("aria-expanded", String(open));
    head.setAttribute("aria-label", open ? t.collapse(game.name) : t.adjust(game.name));
    head.addEventListener("click", () => {
      this.expanded = open ? null : game.exe;
      this.removing = false;
      this.render();
    });
    const card = node("section", "vib-card", head);
    if (open) card.append(...this.sliders(game, describe), this.actions(game));
    return card;
  }

  private sliders({ exe, color: saved }: Game, moved: (color: Color) => void): HTMLElement[] {
    const color = { ...saved };
    return KEYS.map((key) => {
      const [min, max] = RANGES[key];
      const label = texts().vibrance.sliders[key];
      const value = node("span", "vib-value");
      const input = node("input", "vib-slider");
      input.type = "range";
      input.min = String(min);
      input.max = String(max);
      input.setAttribute("aria-label", label);
      const set = (next: number) => {
        color[key] = Math.max(min, Math.min(max, next));
        input.value = String(color[key]);
        input.style.setProperty("--fill", `${((color[key] - min) / (max - min)) * 100}%`);
        value.textContent = formatValue(key, color[key]);
        moved(color);
      };
      const release = () => {
        if (!this.dragging) return;
        this.dragging = false;
        this.paint(exe, { ...color });
      };
      const jump = (next: number) => {
        set(next);
        this.dragging = false;
        this.paint(exe, { ...color });
      };
      set(color[key]);
      input.addEventListener("input", () => {
        this.dragging = true;
        set(Number(input.value));
        invoke("vibrance_preview", { exe, color: { ...color } });
      });
      input.addEventListener("pointerup", release);
      input.addEventListener("change", release);
      input.addEventListener("dblclick", () => jump(UNTOUCHED[key]));
      input.addEventListener(
        "wheel",
        (event) => {
          event.preventDefault();
          jump(color[key] + (event.deltaY < 0 ? 1 : -1));
        },
        { passive: false },
      );
      return node("div", "vib-field", node("div", "vib-field-head", node("span", "", label), value), input);
    });
  }

  private actions(game: Game): HTMLElement {
    const t = texts().vibrance;
    const askAgain = (removing: boolean) => () => {
      this.removing = removing;
      this.render();
    };
    if (this.removing) {
      const remove = button("link-button danger", t.remove, () => {
        this.removing = false;
        this.changeAndShow({ kind: "remove", exe: game.exe });
      });
      return node("div", "vib-actions", node("span", "vib-ask", t.removeAsk), button("link-button", t.cancel, askAgain(false)), remove);
    }
    const fill = (color: Color) => () => this.changeAndShow({ kind: "paint", exe: game.exe, color });
    const share = button("link-button", t.share, async () => {
      const copied = await invoke<boolean>("vibrance_share", { exe: game.exe });
      const current = this.data?.settings.games.find((other) => same(other.exe, game.exe));
      if (copied && current) localStorage.setItem(DISMISSED, offerKey(current));
      this.note = copied ? t.shared(game.name) : t.shareFailed;
      this.render();
    });
    return node(
      "div",
      "vib-actions",
      button("link-button", t.suggest, fill(SUGGESTED)),
      button("link-button", t.reset, fill(UNTOUCHED)),
      share,
      button("link-button danger", t.remove, askAgain(true)),
    );
  }

  private offerCard(offer: Offer): HTMLElement {
    const t = texts().vibrance;
    const { name, exe, color } = offer;
    const close = button("vib-close", "×", () => {
      this.dismiss(offer);
      this.render();
    });
    close.setAttribute("aria-label", t.dismiss);
    const head = node("div", "vib-offer-head", picture({ name, icon: null }), node("div", "vib-text", node("span", "vib-detail", t.offer), node("span", "vib-name", name)), close);
    const values = KEYS.map((key) => node("div", "", node("dt", "", t.short[key]), node("dd", "", formatValue(key, color[key]))));
    const take = button("vib-main", offer.known ? t.replace : t.import, () => {
      this.dismiss(offer);
      this.expanded = exe;
      this.note = t.imported(name);
      this.changeAndShow({ kind: "import", name, exe, color });
    });
    return node("section", "vib-card vib-offer", head, node("dl", "vib-offer-values", ...values), take);
  }

  private dismiss(offer: Offer) {
    localStorage.setItem(DISMISSED, offerKey(offer));
    this.offer = null;
  }

  private async choose() {
    const open = await invoke<Candidate[]>("vibrance_windows");
    this.candidates = open.filter((candidate) => !this.data?.settings.games.some((game) => same(game.exe, candidate.exe)));
    this.render();
  }

  private picker(candidates: Candidate[]): HTMLElement[] {
    const t = texts().vibrance;
    const back = button("vib-back", "", () => {
      this.candidates = null;
      this.render();
    });
    back.append(symbol("", '<path d="M10 3L5 8l5 5"/>'));
    back.setAttribute("aria-label", t.back);
    const head = node("div", "vib-head", back, node("div", "vib-text", node("span", "vib-title", t.addTitle), node("span", "vib-state", t.addHelp)));
    const rows = candidates.map((candidate) => {
      const text = node("span", "vib-text", node("span", "vib-name", candidate.name), node("span", "vib-detail", candidate.exe));
      const row = node("button", "vib-candidate", picture(candidate), text);
      row.addEventListener("click", () => this.add(candidate));
      return row;
    });
    const list = node("div", "vib-candidates", ...(rows.length > 0 ? rows : [node("div", "empty", t.noWindows)]));
    const browse = button("vib-main", t.browse, async () => {
      this.busy = true;
      const picked = await invoke<Candidate | null>("vibrance_pick").finally(() => (this.busy = false));
      if (picked) await this.add(picked);
    });
    return [head, list, browse];
  }

  private async add({ name, exe, icon }: Candidate) {
    const before = this.data?.settings.games.map((game) => game.exe.toLowerCase()) ?? [];
    await this.change({ kind: "add", name, exe, icon });
    const games = this.data?.settings.games ?? [];
    const added = games.find((game) => !before.includes(game.exe.toLowerCase())) ?? games.find((game) => same(game.exe, exe));
    this.note = added && !same(added.exe, exe) ? texts().vibrance.launcher(exe, added.exe) : "";
    this.expanded = added?.exe ?? null;
    this.candidates = null;
    this.render();
  }
}
