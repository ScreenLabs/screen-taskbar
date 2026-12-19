export type TrayKind = "folder" | "image" | "video" | "audio" | "document" | "archive" | "other";

export interface TrayItem {
  path: string;
  name: string;
  folder: string;
  isDir: boolean;
  kind: TrayKind;
}

export const kindIcons: Record<TrayKind, string> = {
  folder: '<path d="M1.5 4.5a1 1 0 0 1 1-1h3.5l1.5 1.5h6a1 1 0 0 1 1 1v6.5a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1z"/>',
  image: '<rect x="2" y="2.5" width="12" height="11" rx="1.5"/><circle cx="6" cy="6.5" r="1.3"/><path d="M2.5 12l3.5-3.5 2.5 2.5 2-2 3 3"/>',
  video: '<rect x="1.5" y="3.5" width="9.5" height="9" rx="1.5"/><path d="M11 7l3.5-2v6L11 9"/>',
  audio: '<path d="M6 12V3.5l7-1.5v8.5"/><circle cx="4.5" cy="12" r="1.5"/><circle cx="11.5" cy="10.5" r="1.5"/>',
  document: '<path d="M3.5 1.5h6l3 3v10h-9z"/><path d="M9.5 1.5v3h3M5.5 8h5M5.5 10.5h5"/>',
  archive: '<rect x="2.5" y="2" width="11" height="12" rx="1.5"/><path d="M8 2v2M8 5v1.5M8 7.5V9M7 10.5h2v2H7z"/>',
  other: '<path d="M3.5 1.5h6l3 3v10h-9z"/><path d="M9.5 1.5v3h3"/>',
};

export function renderTrayCount(el: HTMLElement, count: number) {
  el.hidden = false;
  el.title = count === 0 ? "Solte arquivos aqui pra guardar" : count === 1 ? "1 arquivo na bandeja" : `${count} arquivos na bandeja`;
  el.querySelector(".num")!.textContent = count === 0 ? "" : String(count);
}

export function trayRow(item: TrayItem): HTMLElement {
  const row = document.createElement("div");
  row.className = "tray-row";
  row.dataset.path = item.path;
  row.title = item.path;
  row.innerHTML = `<svg class="tray-icon" viewBox="0 0 16 16" aria-hidden="true">${kindIcons[item.kind]}</svg>`;
  const text = document.createElement("div");
  text.className = "tray-text";
  const name = document.createElement("span");
  name.className = "tray-name";
  name.textContent = item.name;
  const folder = document.createElement("span");
  folder.className = "tray-folder";
  folder.textContent = item.folder;
  text.append(name, folder);
  const remove = document.createElement("button");
  remove.className = "tray-remove";
  remove.setAttribute("aria-label", "Tirar da bandeja");
  remove.textContent = "×";
  row.append(text, remove);
  return row;
}
