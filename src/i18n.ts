import type { Accent, ObsIssue, Widget } from "./render";

export type Lang = "pt" | "en";

export type LanguageSetting = "auto" | Lang;

export const languageNames: Record<Lang, string> = { pt: "Português", en: "English" };

const pt = {
  locale: "pt-BR",
  now: "agora",
  waitingFor: (label: string) => `esperando há ${label}`,
  failedNow: "falhou agora",
  failedAgo: (label: string) => `falhou há ${label}`,
  sectionWaiting: "Esperando você",
  sectionWorking: "Rodando",
  sectionDone: "Terminou",
  countWaiting: (count: number) => `${count} esperando você`,
  countWorking: (count: number) => `${count} rodando`,
  countDone: (count: number) => (count === 1 ? "1 terminou" : `${count} terminaram`),
  untitled: "Sem título",
  widgets: {
    orca: "Chats (Orca e T3)",
    screen: "Screen",
    system: "CPU e RAM",
    gpu: "GPU",
    network: "Rede",
    media: "Música",
    mic: "Microfone",
    obs: "OBS",
    tray: "Bandeja",
  } as Record<Widget, string>,
  chips: {
    orca: "Chats",
    screen: "Screen",
    system: "CPU e RAM",
    gpu: "GPU",
    network: "Rede",
    media: "Música",
    mic: "Mic",
    obs: "OBS",
    tray: "Bandeja",
  } as Record<Widget, string>,
  accents: {
    padrao: "Padrão",
    azul: "Azul",
    verde: "Verde",
    roxo: "Roxo",
    rosa: "Rosa",
    laranja: "Laranja",
    vermelho: "Vermelho",
    ciano: "Ciano",
    amarelo: "Amarelo",
  } as Record<Accent, string>,
  update: "↑ Atualizar",
  updating: "Atualizando…",
  installingVersion: (version: string) => `Instalando a versão ${version}`,
  versionAvailable: (version: string) => `Versão ${version} disponível`,
  clickToUpdate: "Clique pra atualizar agora.",
  andMore: (count: number) => `…e mais ${count}`,
  obsIssues: {
    serverOff: "Ligue o servidor WebSocket no OBS (Ferramentas › Configurações do WebSocket) pra ver REC e LIVE aqui.",
    wrongPassword: "O OBS recusou a senha do WebSocket. Confira em Ferramentas › Configurações do WebSocket e clique em Aplicar.",
    unreachable: "Conectando ao OBS…",
  } as Record<ObsIssue, string>,
  obsLive: "Clique pra abrir o OBS.",
  obsOpen: "OBS aberto. Clique pra abrir.",
  micMuted: "Microfone mutado. Clique pra desmutar.",
  micOn: "Microfone ligado. Clique pra mutar.",
  previous: "Anterior",
  playPause: "Tocar ou pausar",
  next: "Próxima",
  nothingPlaying: "Nada tocando",
  windowsVolume: "Volume do Windows",
  windowsVolumeHint: "Volume geral do Windows, o mesmo do ícone de som da barra de tarefas.",
  replyIn: (source: string) => `Responda no ${source}`,
  replyPlaceholder: "Responder…",
  sent: "Enviado",
  sendFailed: "Não consegui enviar",
  noChats: "Nenhum chat ativo",
  measuring: "Medindo…",
  memory: "Memória",
  widgetHint: (label: string, on: boolean) =>
    `${label}: ${on ? "ligado" : "desligado"}. Clique pra escolher o que aparece, arraste pra mudar a ordem.`,
  barParts: "Partes da barra",
  monitors: "Monitores",
  monitorsAll: "Todos",
  monitorsPrimary: "Só o principal",
  accentColor: "Cor de destaque",
  custom: "Personalizada",
  customColor: "Cor personalizada",
  pickColor: "Escolher a cor",
  checking: "Procurando…",
  updatingTo: (version: string) => `Atualizando pra versão ${version}…`,
  upToDate: "Você está na versão mais nova",
  updateCheckFailed: "Não consegui procurar atualização",
  settings: "Configurações",
  settingsHelp: "Clique num item pra escolher o que aparece · arraste pra mudar a ordem",
  notifyWaiting: "Quando precisa de você",
  notifyDone: "Quando termina",
  notifySound: "Com som",
  noticesNeedChats: "Ligue o Orca ou o T3 pra receber avisos",
  checkForUpdate: "Procurar atualização",
  chatsGroup: "Chats",
  appearance: "Aparência",
  notices: "Avisos",
  showOnBar: "Mostrar na barra",
  partsHint: "Clica num item pra escolher o que aparece nele.",
  lastPiece: "É o último pedaço. Pra esconder o item, desliga \"Mostrar na barra\".",
  visualizer: "Barrinhas no ritmo da música",
  tray: "Bandeja",
  trayEmpty: "Arraste arquivos pra barra pra guardar aqui.",
  trayClear: "Limpar",
  trayRemove: "Tirar da bandeja",
  trayDropHint: "Solte arquivos aqui pra guardar",
  trayCount: (count: number) => (count === 1 ? "1 arquivo na bandeja" : `${count} arquivos na bandeja`),
  partLabels: {
    "orca.waiting": "Esperando você",
    "orca.waiting.word": "Palavra \"esperando você\"",
    "orca.working": "Rodando",
    "orca.working.word": "Palavra \"rodando\"",
    "orca.done": "Terminou",
    "orca.done.word": "Palavra \"terminou\"",
    "screen.icon": "Ícone",
    "screen.number": "Número de jogadores",
    "screen.word": "Palavra \"online\"",
    cpu: "CPU",
    "cpu.word": "Palavra \"CPU\"",
    "cpu.icon": "Ícone da CPU",
    "cpu.number": "Uso da CPU",
    ram: "RAM",
    "ram.word": "Palavra \"RAM\"",
    "ram.icon": "Ícone da RAM",
    "ram.number": "Uso da RAM",
    "gpu.word": "Palavra \"GPU\"",
    "gpu.icon": "Ícone da GPU",
    "gpu.number": "Uso da GPU",
    "net.arrows": "Setinhas",
    "net.down": "Download",
    "net.up": "Upload",
    "net.unit": "Unidade (MB/s)",
    "media.note": "Nota ou barrinhas",
    "media.title": "Nome da música",
    "media.buttons": "Botões",
    "obs.label": "LIVE ou REC",
    "obs.time": "Tempo",
    "tray.icon": "Ícone",
    "tray.count": "Contador",
  } as Record<string, string>,
  partSamples: {
    "orca.waiting": "● 1",
    "orca.waiting.word": "esperando você",
    "orca.working": "· 2",
    "orca.working.word": "rodando",
    "orca.done": "· 3",
    "orca.done.word": "terminaram",
    "screen.word": "online",
    "media.title": "Música tocando",
  } as Record<string, string>,
  startWithWindows: "Iniciar com o Windows",
  language: "Idioma",
  automatic: "Automático",
  errors: {
    empty: "Escreva uma resposta",
    orcaInvalid: "Resposta inválida do Orca",
    orcaUnknownChat: "Chat não encontrado no Orca",
    orcaRefused: "O Orca recusou a resposta",
    orcaUnreachable: "Não consegui falar com o Orca",
    t3UnknownThread: "Thread não encontrada no T3",
    t3Closed: "Abra o T3 Code para responder",
    t3NeedsApp: "Responda no T3",
    t3Refused: "O T3 recusou a resposta",
    t3Unreachable: "Não consegui falar com o T3",
  },
};

export type Texts = typeof pt;

const en: Texts = {
  locale: "en-US",
  now: "now",
  waitingFor: (label) => `waiting ${label}`,
  failedNow: "failed just now",
  failedAgo: (label) => `failed ${label} ago`,
  sectionWaiting: "Waiting for you",
  sectionWorking: "Running",
  sectionDone: "Finished",
  countWaiting: (count) => `${count} waiting for you`,
  countWorking: (count) => `${count} running`,
  countDone: (count) => `${count} finished`,
  untitled: "Untitled",
  widgets: {
    orca: "Chats (Orca and T3)",
    screen: "Screen",
    system: "CPU and RAM",
    gpu: "GPU",
    network: "Network",
    media: "Music",
    mic: "Microphone",
    obs: "OBS",
    tray: "Tray",
  },
  chips: {
    orca: "Chats",
    screen: "Screen",
    system: "CPU and RAM",
    gpu: "GPU",
    network: "Network",
    media: "Music",
    mic: "Mic",
    obs: "OBS",
    tray: "Tray",
  },
  accents: {
    padrao: "Default",
    azul: "Blue",
    verde: "Green",
    roxo: "Purple",
    rosa: "Pink",
    laranja: "Orange",
    vermelho: "Red",
    ciano: "Cyan",
    amarelo: "Yellow",
  },
  update: "↑ Update",
  updating: "Updating…",
  installingVersion: (version) => `Installing version ${version}`,
  versionAvailable: (version) => `Version ${version} is available`,
  clickToUpdate: "Click to update now.",
  andMore: (count) => `…and ${count} more`,
  obsIssues: {
    serverOff: "Turn on the WebSocket server in OBS (Tools › WebSocket Server Settings) to see REC and LIVE here.",
    wrongPassword: "OBS rejected the WebSocket password. Check it in Tools › WebSocket Server Settings and click Apply.",
    unreachable: "Connecting to OBS…",
  },
  obsLive: "Click to open OBS.",
  obsOpen: "OBS is open. Click to bring it up.",
  micMuted: "Microphone muted. Click to unmute.",
  micOn: "Microphone on. Click to mute.",
  previous: "Previous",
  playPause: "Play or pause",
  next: "Next",
  nothingPlaying: "Nothing playing",
  windowsVolume: "Windows volume",
  windowsVolumeHint: "Windows master volume, the same as the sound icon on the taskbar.",
  replyIn: (source) => `Reply in ${source}`,
  replyPlaceholder: "Reply…",
  sent: "Sent",
  sendFailed: "Couldn't send",
  noChats: "No active chats",
  measuring: "Measuring…",
  memory: "Memory",
  widgetHint: (label, on) => `${label}: ${on ? "on" : "off"}. Click to choose what it shows, drag to reorder.`,
  barParts: "Bar parts",
  monitors: "Monitors",
  monitorsAll: "All",
  monitorsPrimary: "Primary only",
  accentColor: "Accent color",
  custom: "Custom",
  customColor: "Custom color",
  pickColor: "Pick the color",
  checking: "Checking…",
  updatingTo: (version) => `Updating to version ${version}…`,
  upToDate: "You're on the latest version",
  updateCheckFailed: "Couldn't check for updates",
  settings: "Settings",
  settingsHelp: "Click an item to choose what it shows · drag to reorder",
  notifyWaiting: "When a chat needs you",
  notifyDone: "When a chat finishes",
  notifySound: "With sound",
  noticesNeedChats: "Turn on Orca or T3 to get notifications",
  checkForUpdate: "Check for updates",
  chatsGroup: "Chats",
  appearance: "Appearance",
  notices: "Notifications",
  showOnBar: "Show on the bar",
  partsHint: "Click an item to choose what it shows.",
  lastPiece: "It's the last piece. To hide the item, turn off \"Show on the bar\".",
  visualizer: "Bars that move with the music",
  tray: "Tray",
  trayEmpty: "Drag files onto the bar to keep them here.",
  trayClear: "Clear",
  trayRemove: "Remove from the tray",
  trayDropHint: "Drop files here to keep them",
  trayCount: (count) => (count === 1 ? "1 file in the tray" : `${count} files in the tray`),
  partLabels: {
    "orca.waiting": "Waiting for you",
    "orca.waiting.word": "Word \"waiting for you\"",
    "orca.working": "Working",
    "orca.working.word": "Word \"working\"",
    "orca.done": "Done",
    "orca.done.word": "Word \"done\"",
    "screen.icon": "Icon",
    "screen.number": "Player count",
    "screen.word": "Word \"online\"",
    cpu: "CPU",
    "cpu.word": "Word \"CPU\"",
    "cpu.icon": "CPU icon",
    "cpu.number": "CPU usage",
    ram: "RAM",
    "ram.word": "Word \"RAM\"",
    "ram.icon": "RAM icon",
    "ram.number": "RAM usage",
    "gpu.word": "Word \"GPU\"",
    "gpu.icon": "GPU icon",
    "gpu.number": "GPU usage",
    "net.arrows": "Arrows",
    "net.down": "Download",
    "net.up": "Upload",
    "net.unit": "Unit (MB/s)",
    "media.note": "Note or bars",
    "media.title": "Song title",
    "media.buttons": "Buttons",
    "obs.label": "LIVE or REC",
    "obs.time": "Time",
    "tray.icon": "Icon",
    "tray.count": "Count",
  },
  partSamples: {
    "orca.waiting": "● 1",
    "orca.waiting.word": "waiting for you",
    "orca.working": "· 2",
    "orca.working.word": "working",
    "orca.done": "· 3",
    "orca.done.word": "done",
    "screen.word": "online",
    "media.title": "Song playing",
  },
  startWithWindows: "Start with Windows",
  language: "Language",
  automatic: "Automatic",
  errors: {
    empty: "Write a reply",
    orcaInvalid: "Invalid response from Orca",
    orcaUnknownChat: "Chat not found in Orca",
    orcaRefused: "Orca rejected the reply",
    orcaUnreachable: "Couldn't reach Orca",
    t3UnknownThread: "Thread not found in T3",
    t3Closed: "Open T3 Code to reply",
    t3NeedsApp: "Reply in T3",
    t3Refused: "T3 rejected the reply",
    t3Unreachable: "Couldn't reach T3",
  },
};

export const tables: Record<Lang, Texts> = { pt, en };

let current: Lang = "pt";

export function setLang(next: unknown): boolean {
  const lang: Lang = next === "pt" ? "pt" : "en";
  if (lang === current) return false;
  current = lang;
  return true;
}

export function currentLang(): Lang {
  return current;
}

export function texts(): Texts {
  return tables[current];
}

export function languageOptions(): [LanguageSetting, string][] {
  return [["auto", texts().automatic], ...(Object.keys(tables) as Lang[]).map((lang): [LanguageSetting, string] => [lang, languageNames[lang]])];
}

const numberFormats = new Map<string, Intl.NumberFormat>();

export function formatNumber(value: number, fractionDigits = 0): string {
  const locale = texts().locale;
  const key = `${locale}:${fractionDigits}`;
  let format = numberFormats.get(key);
  if (!format) {
    format = new Intl.NumberFormat(locale, { minimumFractionDigits: fractionDigits, maximumFractionDigits: fractionDigits });
    numberFormats.set(key, format);
  }
  return format.format(value);
}

function owns(table: object, key: string): boolean {
  return Object.prototype.hasOwnProperty.call(table, key);
}

function plainText(key: string | null): string | null {
  if (!key || !owns(texts(), key)) return null;
  const value = (texts() as Record<string, unknown>)[key];
  return typeof value === "string" ? value : null;
}

export function localize(root: ParentNode) {
  document.documentElement.lang = texts().locale;
  for (const node of Array.from(root.querySelectorAll<HTMLElement>("[data-i18n], [data-i18n-title], [data-i18n-label]"))) {
    const text = plainText(node.getAttribute("data-i18n"));
    if (text !== null && node.textContent !== text) node.textContent = text;
    const title = plainText(node.getAttribute("data-i18n-title"));
    if (title !== null) node.title = title;
    const label = plainText(node.getAttribute("data-i18n-label"));
    if (label !== null) node.setAttribute("aria-label", label);
  }
}

export function replyError(code: unknown): string {
  const errors: Record<string, string> = texts().errors;
  return typeof code === "string" && owns(errors, code) ? errors[code] : texts().sendFailed;
}
