import { texts } from "./i18n";
import type { Widget } from "./render";

export type PartId =
  | "orca.waiting"
  | "orca.waiting.word"
  | "orca.working"
  | "orca.working.word"
  | "orca.done"
  | "orca.done.word"
  | "screen.icon"
  | "screen.word"
  | "cpu"
  | "cpu.word"
  | "cpu.icon"
  | "ram"
  | "ram.word"
  | "ram.icon"
  | "ram.percent"
  | "gpu.word"
  | "gpu.icon"
  | "net.arrows"
  | "net.down"
  | "net.up"
  | "net.unit"
  | "media.note"
  | "media.title"
  | "media.buttons"
  | "obs.label"
  | "obs.time"
  | "tray.count";

export type Parts = Record<string, boolean>;

const OFF_BY_DEFAULT: PartId[] = ["cpu.icon", "ram.icon", "gpu.icon", "ram.percent"];

export function partOn(parts: Parts, id: PartId): boolean {
  return parts[id] ?? !OFF_BY_DEFAULT.includes(id);
}

export interface PartSpec {
  id: PartId | null;
  key: string;
  anchor: boolean;
  parent: PartId | null;
  preview: boolean;
  sample: () => string;
  label: () => string;
}

function spec(key: string, sample: string | null, options: { fixed?: boolean; anchor?: boolean; parent?: PartId; container?: boolean } = {}): PartSpec {
  return {
    id: options.fixed ? null : (key as PartId),
    key,
    anchor: options.anchor ?? false,
    parent: options.parent ?? null,
    preview: !options.container,
    sample: () => sample ?? texts().partSamples[key] ?? "",
    label: () => texts().partLabels[key] ?? key,
  };
}

export const itemParts: Record<Widget, PartSpec[]> = {
  orca: [
    spec("orca.waiting", null, { anchor: true }),
    spec("orca.waiting.word", null, { parent: "orca.waiting" }),
    spec("orca.working", null, { anchor: true }),
    spec("orca.working.word", null, { parent: "orca.working" }),
    spec("orca.done", null, { anchor: true }),
    spec("orca.done.word", null, { parent: "orca.done" }),
  ],
  screen: [spec("screen.icon", "◉"), spec("screen.number", "128", { fixed: true, anchor: true }), spec("screen.word", null)],
  system: [
    spec("cpu", "CPU 12%", { anchor: true, container: true }),
    spec("cpu.word", "CPU", { parent: "cpu" }),
    spec("cpu.icon", "▣", { parent: "cpu" }),
    spec("cpu.number", "12%", { fixed: true, parent: "cpu" }),
    spec("ram", "RAM 6,1 GB", { anchor: true, container: true }),
    spec("ram.word", "RAM", { parent: "ram" }),
    spec("ram.icon", "▤", { parent: "ram" }),
    spec("ram.number", "6,1 GB", { fixed: true, parent: "ram" }),
  ],
  gpu: [spec("gpu.word", "GPU"), spec("gpu.icon", "▣"), spec("gpu.number", "30%", { fixed: true, anchor: true })],
  network: [spec("net.arrows", "↓↑"), spec("net.down", "1,2", { anchor: true }), spec("net.up", "0,3", { anchor: true }), spec("net.unit", "MB/s")],
  media: [spec("media.note", "♪", { anchor: true }), spec("media.title", null, { anchor: true }), spec("media.buttons", "⏮ ⏯ ⏭", { anchor: true })],
  mic: [],
  obs: [spec("obs.label", "LIVE", { anchor: true }), spec("obs.time", "1:23", { anchor: true })],
  tray: [spec("tray.icon", "▭", { fixed: true, anchor: true }), spec("tray.count", "3")],
  vibrance: [],
};

export function pieceLit(parts: Parts, piece: PartSpec): boolean {
  const self = piece.id === null || partOn(parts, piece.id);
  return self && (piece.parent === null || partOn(parts, piece.parent));
}

export function canToggle(parts: Parts, widget: Widget, id: PartId): boolean {
  const piece = itemParts[widget].find((candidate) => candidate.id === id);
  if (!piece) return false;
  if (piece.parent !== null && !partOn(parts, piece.parent)) return false;
  if (!partOn(parts, id)) return true;
  const after = togglePart(parts, id);
  return itemParts[widget].some((candidate) => candidate.anchor && pieceLit(after, candidate));
}

export function previewText(parts: Parts, widget: Widget): string {
  return itemParts[widget]
    .filter((piece) => piece.preview && pieceLit(parts, piece))
    .map((piece) => (piece.key === "ram.number" && partOn(parts, "ram.percent") ? "42%" : piece.sample()))
    .join(" ");
}

export function togglePart(parts: Parts, id: PartId): Parts {
  return { ...parts, [id]: !partOn(parts, id) };
}
