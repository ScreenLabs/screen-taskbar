# Screen Taskbar — design

Date: 2026-12-18

## Intent

The owner saw a custom Windows taskbar on Twitter and wants an open-source one of his own. It is for him and the Screen staff/players who want it: widgets drawn inside the Windows taskbar that show what he glances at all day — the Screen network's online player count, CPU and RAM, and which of his Orca agent chats finished or need an answer — without opening anything.

Success: it lives inside the taskbar's empty left area all day, never takes screen space from apps, never covers taskbar icons, costs almost no RAM, and the amber "esperando você" chip is the thing that tells him an agent needs him.

## Goals

- Revised 2026-12-18 after the owner saw the first strip running: no extra bar. The widgets sit **inside** the native taskbar, in its empty left area (mockup A: `assets/2026-12-18-in-taskbar-mockup.html`), on the primary monitor.
- Order, left to right: Orca (the waiting chat as a named chip, then counts per state as dots + numbers), Screen icon + online count + "online", CPU, RAM (label above value, two lines).
- Clicking the Orca group brings Orca to front; hovering it lists the chat names. (Superseded by v2 below.)
- No screen space is reserved: maximized windows are unaffected.
- Starts with Windows.
- Open source on GitHub under the `ScreenLabs` org, MIT license; built for the owner and the Screen crowd.

## Non-goals

- Replacing the Windows taskbar (app buttons, tray, start menu, clock stay native).
- Multi-monitor support (primary monitor only for v1).
- Code signing the exe (SmartScreen will warn on first install; a certificate costs money).
- Other widgets (weather, stocks). The owner turns off the native Widgets (weather) button himself (Settings › Personalização › Barra de tarefas › Widgets); Windows blocks changing it from the registry.

## Anti-goals

- Heavy runtime: if the bar showing RAM uses 150 MB of RAM, it failed. This is why Electron and Compose Desktop are out. Owner accepted Tauri's realistic 50–100 MB total (WebView2 processes included); stay inside that: no blur/backdrop-filter, no constant repaints, update only changed DOM nodes.
- Covering the taskbar's own icons, or fighting the native taskbar (flicker, z-order glitches). When the centered icons grow left, the widgets shrink or drop parts instead of overlapping.
- Showing over a fullscreen game or presentation.
- Requiring the Orca user to configure hooks or tokens to see their chats.
- Breaking for staff who don't use Orca: the Orca side just stays empty.

## Approaches considered

1. **Own app in Tauri (chosen).** HTML/CSS UI so it can match the Twitter look (dark glass, rounded chips); Rust side does the Windows work (window placement over the taskbar, CPU/RAM, Minecraft ping, running the Orca CLI). ~10 MB, low RAM, fully ours.
2. **Widgets for Zebar.** Fastest start, CPU/RAM built in, but everyone installs Zebar first, the project becomes a widget pack, and the Minecraft ping (raw TCP) can't run inside a web widget, so a helper process is needed anyway.
3. **Own app in C# WPF.** Native and solid, but matching the visual look costs more effort than HTML/CSS.

Rejected outright: Electron and Compose Desktop (RAM cost, see anti-goals). PowerToys has no custom bar capability.

The owner picked 1.

## Decided

### Layout (owner picked "A" inside the taskbar)

```
[● Fazenda · esperando você] ●2 ●1 │ [S] 299 online │ CPU  RAM      [⊞ 🔍 ... centered taskbar icons ...]        [tray] [clock]
                                                    19%  30 GB
```

- A borderless, transparent, topmost, non-activating window placed over the taskbar's left area: left edge = taskbar left + 12px, height = taskbar height, right edge never past the Start button's left edge − 12px.
- No background of its own: text sits directly on the taskbar. Text `#e8ecf5`, 12px, numbers semibold, labels 60% opacity, separators 1px `rgba(255,255,255,.14)` 20px tall.
- Waiting chip: pill `rgba(255,255,255,.08)`, amber blinking dot, "Nome · esperando você"; only the most recent waiting chat gets a pill. If more than one is waiting, the amber count shows the rest.
- Counts: amber (waiting), blue (working), green (done) dots with numbers; a state with zero is not shown. Hover over the Orca group shows a tooltip-like list of chat names with their state.
- When space is short, drop in this order: the pill (keep amber count), the word "online", RAM, CPU. Never overlap the Start button.
- Hidden while a fullscreen app runs (`SHQueryUserNotificationState` busy / D3D fullscreen / presentation) and while the taskbar is auto-hidden or not on the bottom edge.
- Player-facing text is PT-BR.
- Reference mockup: `assets/2026-12-18-in-taskbar-mockup.html`, option A, drawn over the owner's own taskbar screenshot.
- The earlier strip mockup (`assets/2026-12-18-layout-mockups.html`, C) is superseded.

### Orca chips

- Source: `orca agent list --json` on the local host only (paired remote Orca servers are out of scope for v1) (Orca CLI; path in `ORCA_CLI_COMMAND` when available, else `orca` on PATH), polled every ~3 s. Fields used: `orcaSessionId`, `title`, `state`, `updatedAt`.
- States: `working` → blue dot; `waiting` or `blocked` → amber blinking dot + "esperando você" (both mean the agent needs a person); `done` → green ✓.
- Both `kind: chat` and `kind: terminal` agents get chips (a terminal Claude waiting for permission is the main "needs you" case). A terminal agent gets a new id after `/clear`; treat it as a new chip.
- Which chats show: every `working`, `waiting`, `blocked`; `done` only if it finished in the last 30 minutes (owner's proposal accepted as default). A done chip also disappears once the owner opens that chat.
- If Orca is not installed or the CLI fails, the left side is empty, silently.
- Click: brings Orca to front (Orca has no route to open a specific chat); clicking also marks done chats as seen.

### Screen online

- Minecraft Server List Ping against `redescreen.com` (SRV `_minecraft._tcp.redescreen.com` → `porkin.redescreen.com:25565`), every 30 s. Shows `players.online`. Verified 2026-12-18: the ping returned 334 while Mango's network-wide online list returned 330 at the same moment, so the proxy ping is the network total and needs no token.
- If the ping fails, keep the last value dimmed; show `—` if there was never a value.
- Icon: the network's own server-list icon (owner's choice over a redrawn one). The ping response's `favicon` (64×64 PNG data URL) is used live, so an event icon change shows up in the bar; `assets/screen-icon.png` is a copy of today's icon, used until the first successful ping and whenever the ping never returned one.

### System

- CPU % and RAM used in integer GB, every 1 s.

### Behaviour

- Not an AppBar (reserves nothing). Re-asserts topmost so the taskbar never covers it after the taskbar is clicked.
- Follows the taskbar: re-positions when the taskbar rect, DPI or Start button position changes.
- Starts with Windows (per-user autostart).
- Not shown in the taskbar/Alt-Tab itself.

## Left to the builder

- Tauri version, project layout, crate choices (`sysinfo` or raw Win32 for CPU/RAM, any MC ping crate or a hand-rolled one).
- How to find the Start button's left edge (UI Automation on `Shell_TrayWnd`, AutomationId `StartButton`, is the expected route) and how often to re-check it.
- How "the owner opened the chat" is detected for dismissing done chips (e.g. state changes, a local "seen" set on click).
- How click-to-open works: the Orca CLI has no explicit "focus chat" command today (`orca agent show` gives the pane). Find the best available way (CLI, `orca://` URL, or at least bring Orca to front); if nothing opens the exact chat, say so.
- Config file location and format (Screen host, poll intervals, done-chip window).
- Chip overflow when there are many chats (truncate titles, then collapse into "+N").
- How the Orca CLI is spawned without flashing a console window.
- Build and release for GitHub (a zipped exe or Tauri's default bundle is fine).

## v2 — panel, replies, notifications, media, settings, updates

Revised 2026-12-18. The owner found the colored dots unintuitive ("muito pouco intuitivo os circulinhos") and asked for something clickable that shows what each chat is doing, then picked these extras. Mockup: `assets/2026-12-18-orca-panel-mockup.html` (indicator A and the panel). Where v2 and the sections above disagree, v2 wins.

### Bar, left to right

```
[● 1 esperando você · 7 rodando · 2 terminaram] │ [S] 299 online │ CPU  RAM │ ♪ Título — Artista ⏮ ⏯ ⏭      [⊞ ...]
                                                                     19%  30 GB
```

- **Orca indicator (owner picked A, words):** one pill. Parts with a zero count are left out. The waiting part is amber with the blinking dot; the rest is normal text. With nothing waiting it reads `7 rodando · 2 terminaram`. No agents at all: the group is hidden.
- **Waiting too long:** when the oldest waiting chat has waited 10 minutes or more, the waiting part turns red (`#ff5d5d`) instead of amber. Waiting time = now − that agent's `updatedAt`.
- **Media:** a note glyph, `Título — Artista` truncated to 180 px, then previous / play-pause / next buttons. Hidden when Windows reports no media session.
- **Drop order when space is short:** `· N terminaram`, the media title (buttons stay), the word "online", `· N rodando`, the whole media group, RAM, CPU. The waiting part never drops. A separator next to a dropped group drops with it.

### Orca panel (click on the indicator)

- A second window `panel`, opened above the taskbar with its left edge at the indicator's left edge, 380 px wide, height fits content up to 60% of the work area then scrolls. Dark card like the Windows calendar flyout. It takes focus (it has a text field) and closes on blur, Esc, or a second click on the indicator.
- Sections in order: **Esperando você**, **Rodando**, **Terminou** (done within the last 30 min, as today). Empty sections are left out. Within a section, newest `updatedAt` first.
- Each row: state dot, title (empty becomes "Sem título"), right-aligned time ("agora" under 1 min, "N min", "N h"; waiting rows say "esperando há N min", red at 10 min or more), then `repo · workspace` muted, then `lastAssistantMessage` clamped to two lines. Orca already caps that message at 200 chars.
- **Replying (kind `chat`, state `waiting` only):** the row has a text field "Responder…". Enter runs `orca agent send <orcaSessionId> <text> --json` (no `--now`). While sending the field is disabled; on success it shows "Enviado" and clears; on failure it shows the error in red under the field and keeps the text. Never retry automatically.
- Terminal agents cannot be messaged by `agent send` (Orca refuses them), and a `blocked` agent is usually stuck on a permission prompt that a queued message would not answer. Both show "Responda no Orca" instead of the field. (Builder's call.)
- Clicking a row anywhere outside the text field brings Orca to front (same as v1; Orca cannot open a specific chat).
- Opening the panel marks every visible done chat as seen (replaces v1's mark-on-click).

### Notifications

- Windows toasts via the Tauri notification plugin.
- A chat entering waiting/blocked: title `<Título> precisa de você`, body its `lastAssistantMessage` cut to 120 chars.
- A chat entering done: title `<Título> terminou`, no body.
- Only on a state transition seen between two polls. The first poll after the app starts never notifies (no flood on boot). One toast per agent per transition.
- Can be switched off in settings. Clicking a toast does nothing special for now.
- Toasts ride on the Orca poll: with the Orca group hidden there is no polling and so no toasts. If Orca's own notifications turn out to duplicate these, the owner switches ours off in the menu. (Builder's call.)

### System panel (click on CPU or RAM)

- Same flyout style, anchored at the CPU/RAM group. Two short lists: top 5 by CPU %, top 5 by memory, processes grouped by executable name and summed (all `chrome.exe` together), with the summed process count when more than one ("Chrome (23)").
- Refreshes every 2 s, and process sampling only runs while the panel is open.

### Settings (right-click on the bar)

- Right-click opens our own native menu instead of the WebView2 one: checkable items **Orca**, **Screen**, **CPU e RAM**, **Música**, **Notificações**, **Iniciar com o Windows**, a separator, **Sair**.
- Saved in `config.toml` under `[show]` plus `notifications` and `autostart` flags. Defaults: everything on.
- A hidden group also stops its polling (no Orca CLI calls when Orca is off).

### Auto-update and releases

- Tauri updater plugin against GitHub Releases of `ScreenLabs/screen-taskbar` (`latest.json`). Checks on start and every 6 h. When an update exists it downloads, installs in passive mode and restarts itself.
- Releases are built by a GitHub Actions workflow on a `v*` tag: NSIS installer, updater signature, `latest.json`.
- The updater public key goes in `tauri.conf.json` (public by design). The private key and its password exist only as GitHub Actions secrets and on no disk in the repo. Nothing secret is ever committed.
- The builder generates the key pair (`tauri signer generate`), sets the two repo secrets with `gh secret set` after the owner OKs that step, and keeps a backup of the private key outside the repo (in the owner's user folder), telling him to also save it in a safe place: losing it means every install stops updating and has to be reinstalled by hand. (Builder's call.)
- v1 installs (0.1.0) have no updater; they reinstall once by hand.
- On every start the autostart entry is rewritten to the current exe path, so an install to a new folder keeps starting with Windows.

### v2 non-goals

- Extras on the Screen side (down alert, daily chart, copy IP, online per mode): offered, the owner did not pick them.
- Replying to terminal agents, opening a specific chat, approving permission prompts from the panel.
- Album art.

### v2 left to the builder

- Media API: `GlobalSystemMediaTransportControlsSessionManager` (windows crate `Media_Control`) is the expected route; event subscription or a 1 s poll, either is fine.
- How the panel window is positioned and shown without stealing focus from the bar's non-activating window, and how blur-to-close is detected.
- Grouping key and display name for processes (file description vs exe name).
- Updater check interval details, error handling when offline (silent).

### v2.1 — music panel and on-demand panel (owner, 2026-12-18)

- Clicking the music title or note opens a third panel kind, **Música**, in the same flyout: album art (96 px, rounded) on the left; full title (up to 2 lines), artist, album and the source app ("Spotify", "Chrome") on the right; a thin progress bar with `m:ss` elapsed and total; large previous / play-pause / next buttons. It follows track changes live. With no media session it shows "Nada tocando". This replaces the v2 non-goal "album art".
- The three transport buttons in the bar keep working without opening the panel.
- RAM (owner picked): the panel window is created when it opens and destroyed when it closes, so a closed panel costs no memory. Opening takes a fraction of a second longer.
- The 0.2.0 release is published only after the owner tests the installed build.

## v3 — every monitor, settings panel, GPU and network (owner, 2026-12-18)

The owner has two monitors and the bar only shows on the primary one: "tem que aparecer em todas telas, ou ter uma config para aparecer". He also asked for a settings panel ("devemos fazer tipo um painel de config?") and picked two new readings, network speed and GPU. Where v3 and the sections above disagree, v3 wins. Release as 0.3.0, after the owner tests the installed build.

### Approaches

- **Monitors.** One bar window per taskbar (picked): Windows draws a separate taskbar on each monitor (`Shell_TrayWnd` on the primary, one `Shell_SecondaryTrayWnd` per other monitor, each with its own Start button), so each gets its own bar placed by the same rule as today. One wide window spanning monitors cannot sit inside two taskbars at different positions; a fixed number of windows in `tauri.conf.json` breaks when a monitor is plugged or unplugged.
- **Settings UI.** A fourth panel kind in the existing flyout (owner picked) over a normal window with a title bar: same look as the Orca and music panels, closes on click outside, created on open and destroyed on close like the others.
- **GPU.** Windows performance counters, usage only, any vendor (owner picked) over NVIDIA's NVML (usage and temperature, NVIDIA only) and the undocumented-ish D3DKMT adapter data (any vendor, usage and temperature, more fragile).
- **Network.** Interface byte counters from Windows, hardware interfaces only. Summing every interface double counts: the owner's PC has a WSL virtual adapter next to the real Ethernet card.

### Every monitor

- `monitors = "all" | "primary"` in config, default `all`. With `all`, every taskbar Windows shows gets a bar; with `primary`, only `Shell_TrayWnd`. If the user turned off "show taskbar on all displays", there are no secondary taskbars and so no extra bars.
- Placement per taskbar is the v1 rule: inside that taskbar's empty left area, right edge at its Start button minus the margin. Each taskbar's own Start button is looked up (UI Automation, `AutomationId` `StartButton`) under that taskbar window. Measured on the owner's PC: secondary taskbar `-1920,1032,0,1080`, its Start button at x `-1312`.
- Each bar is owned by its own taskbar window, so it stays above that taskbar and hides with it.
- Bars appear and disappear within about a second when a monitor is plugged, unplugged, or a taskbar is moved or resized.
- **Fullscreen is per monitor** (builder's call): a bar hides only when the foreground window is fullscreen on that bar's monitor (its rect covers the monitor; the desktop and shell windows don't count). Today one fullscreen game hides the bar everywhere; with two monitors the other bar should stay. Auto-hide taskbar still hides every bar (it is a global setting).
- All bars show the same data: one set of pollers, every event goes to every bar. Each bar fits its own width with the existing drop order.
- A panel (any kind) opens above the bar that was clicked, clamped to that monitor's work area. Opening a panel from another bar closes the open one first. The right-click menu opens on the clicked bar.
- Each extra bar costs memory (one more WebView). The builder measures it and reports the number; no target beyond "don't double".

### Settings panel

- Right-click on any bar opens the native menu with two items: **Configurações…** and **Sair**. The quick checkboxes of v2 move into the panel (builder's call: one place to change things, nothing to keep in sync).
- **Configurações…** opens the fourth panel kind, anchored above the clicked bar at the click position, same card style, title "Configurações". Every change applies and saves at once (no Save button), and every bar updates live.
- Sections, in order:
  - **Barra** — a list of the six widgets in bar order, each row with a drag handle, its name and an on/off switch: **Orca**, **Screen**, **CPU e RAM**, **GPU**, **Rede**, **Música**. Dragging a row changes the order on every bar. Default order is that list.
  - **Monitores** — two choices: "Todos os monitores" / "Só o principal".
  - **Aparência** — switch **Modo compacto**.
  - **Avisos** — switches **Quando precisa de você**, **Quando termina**, **Com som**.
  - **Sistema** — switch **Iniciar com o Windows**; a muted line with the version ("Versão 0.3.0").
- Config keys: `order` (list of widget names), `[show]` gains `gpu` and `network`, `monitors`, `compact`, `notify_waiting`, `notify_done`, `notify_sound`. The v2 `notifications` key migrates: a config with `notifications = false` loads with both `notify_waiting` and `notify_done` off. Unknown or missing names in `order` are dropped or appended in default order, so a hand-edited file never loses a widget.
- With the Orca widget off there is no Orca polling and so no toasts; the three **Avisos** switches then show dimmed with the muted line "Ligue o Orca na barra pra receber avisos" (builder's call).
- Defaults: everything on except `compact` and `notify_sound` (toasts are silent today; sound on uses the Windows default toast sound).
- A widget switched off stops its polling, as in v2 (GPU and network counters are not read while hidden).
- Drop order when space is short, with the new widgets: `· N terminaram`, the media title, the network reading, the word "online", the GPU reading, `· N rodando`, the whole media group, RAM, CPU. The drop order stays fixed whatever the user's bar order is. The waiting part never drops.

### Compact mode

- Words go, numbers stay, and every number keeps a mark that says what it is:
  - Orca: `1 esperando você · 7 rodando · 2 terminaram` becomes `● 1 · 7 · 2`, the three counts in the colors of their states (amber or red waiting, normal running, muted done). Zero parts are still left out.
  - Screen: the logo and the count, no word "online".
  - CPU, RAM, GPU: a small icon each instead of the word, then the number.
  - Network: `↓ 2,4 ↑ 0,1` in MB/s with no unit, always one decimal, so idle reads `↓ 0,0 ↑ 0,0` (builder's call).
  - Music: note and buttons, no title.
- Hovering a compact value shows the full text as a tooltip.

### GPU

- Usage % like Task Manager: from the `\GPU Engine(*)\Utilization Percentage` counters, sum each engine's utilization across processes, then take the busiest engine; clamp 0–100. Read every system tick (1 s).
- Two graphics cards: the busiest engine across all adapters (builder's call).
- Bar: `GPU 34%` next to CPU and RAM, same width rules as CPU so it does not jitter. Clicking it opens the System panel.
- No counters (old driver, remote session): the GPU reading is hidden, no error.

### Network

- Hardware interfaces only, that are up (Windows flags them as hardware; virtual adapters like WSL, Hyper-V and VPN don't count). Every such interface is summed, so wired plus Wi-Fi adds up (builder's call). Rate = byte delta / elapsed time, every system tick.
- Bar: `↓ 2,4 MB/s ↑ 120 KB/s`. PT-BR decimal comma; under 10 one decimal, from 10 whole numbers; KB/s under 1 MB/s, `0 KB/s` when idle. Fixed width per number so it does not jitter. Clicking it opens the System panel.

### T3 Code in v3 (owner, 2026-12-18)

- The owner asked to ship PR #1 (T3 Code threads next to Orca chats) in the same release. Its right-click switches for Orca and T3 move into the settings panel like the rest: the bar list row "Chats (Orca e T3)" hides or shows both, and a **Chats** section has one switch each, **Orca** and **T3 Code**.
- Notices from both sources follow the **Avisos** switches; a failed T3 thread counts as "Quando termina". With both sources off, the Avisos switches are dimmed with "Ligue o Orca ou o T3 pra receber avisos".

### v3 non-goals

- GPU temperature and per-process GPU or network usage.
- A different widget set per monitor.
- Screen ping and a keyboard shortcut (offered, not picked).

### v3 left to the builder

- How bar windows are created and destroyed at runtime (label scheme, which thread) and how capabilities cover them.
- Taskbar enumeration and rect source per taskbar.
- Drag-and-drop implementation in the settings list.
- The compact-mode icons (simple inline SVGs matching the existing note glyph).

## v3.1 — update prompt (owner, 2026-12-18)

The owner wanted updates without having to reopen the app ("aparecer pra att"). Picked: show a button and auto-install after an hour, plus a check button in the settings panel.

- The app checks for a new version on start and every 30 minutes (was 6 hours).
- When one exists, every bar shows a green pill `↑ Atualizar` before the widgets (tooltip "Versão X disponível. Clique pra atualizar agora."). Clicking it downloads, installs and restarts; while it works the pill reads "Atualizando…". If the install fails, the pill comes back.
- If nobody clicks within 1 hour of the update being found, it installs by itself, but never while a fullscreen app is in the foreground on any monitor; it waits until there is none (builder's call: the passive installer window would interrupt a game).
- Settings › Sistema: next to "Versão X", a "Procurar atualização" button. It checks right away: "Procurando…", then "Você está na versão mais nova", or "Atualizando pra versão X…" and installs, or the error "Não consegui procurar atualização".
- Installs on 0.3.0 still pick up 0.3.1 the old way (start or within 6 hours); the prompt applies from 0.3.1 on.

## v3.2 — music panel volume is the Windows volume (owner, 2026-12-18)

The owner expected the music panel slider to match the Windows volume flyout, not Spotify's per-app mixer level. The slider now reads and sets the master volume of the default output device (the same number as the taskbar sound icon), labelled "Volume do Windows". Spotify's own in-app volume stays separate (it can only be set through the Spotify Web API with Premium; not picked).


## v4 — microphone, update notes, accent color, OBS (owner, 2026-12-18)

The owner asked for more ideas and picked four: a microphone switch, the changelog on the update pill, an accent color, and OBS on the bar. Ships as 0.4.0.

### Approaches

- OBS status: the obs-websocket v5 server (built into OBS 28+) is the only source of record/stream state and elapsed time; reading the OBS window title or log files gives neither reliably. Picked websocket. The password is read from OBS's own `%APPDATA%\obs-studio\plugin_config\obs-websocket\config.json` (`server_password`, `server_port`, `auth_required`), so the owner never types it (builder's call; his OBS has auth on and the server off).
- Accent: a free color picker was offered; the owner picked a ready palette.
- Update notes: a native tooltip on the pill (picked, "passar o mouse") versus a click-open panel. Tooltip keeps the one-click install.

### Microphone

- New widget `mic` (default on, in the Barra list and the order, label "Microfone"). Always shown: a mic icon; muted = red icon with a slash, tooltip "Microfone mutado. Clique pra desmutar."; live = tooltip "Microfone ligado. Clique pra mutar.".
- Click toggles mute. State shown is the default capture device (eConsole). The toggle sets the new state on every active capture device, so a webcam mic and a headset mic both go quiet ("mic do Windows inteiro"; builder's call).
- Polled every second so a headset mute button or the Windows flyout shows up on the bar. No capture device: the widget hides.

### Update notes on ↑ Atualizar

- The `update` event carries `{version, notes}`; notes come from the updater's `body` (the release body, which the release workflow fills from `CHANGELOG.md`).
- Tooltip: `Versão X disponível` + blank line + the changelog lines with `- ` turned into `• ` + blank line + `Clique pra atualizar agora.` Without notes it stays the old one-line tooltip.

### Accent color

- Settings › Aparência gets a row "Cor de destaque" with 8 swatches: Azul (default), Verde, Roxo, Rosa, Laranja, Vermelho, Ciano, Amarelo. Config key `accent` (lowercase name or `#rrggbb`; anything else falls back to azul). The owner later asked for a free color too: a 9th rainbow swatch "Personalizada" opens an inline hue slider (bright colors only, saturation 85%, lightness 65%); the Windows color dialog is not used because it would take focus and close the panel.
- The accent paints: bar widget icons and meter words (CPU, RAM, GPU, net arrows, music note, live mic), and in the panel the switches, the selected choice, slider fills and buttons. Status colors keep their meaning: working blue, waiting orange, done green, overdue/muted red, update pill green. A muted mic also gets a red pill background so it never reads like a live mic under the Vermelho accent.
- Default azul (#4ea1ff) means the bar icons turn blue on update, a visible change from today's white icons (builder's call: the color has to show somewhere on the bar or the setting does nothing there).

### OBS

- New widget `obs` (default on, label "OBS"). Hidden unless an OBS process (`obs64.exe`) is running.
- OBS open, websocket reachable: idle shows a gray `●` and "OBS"; recording shows red `● REC 12:34`; streaming shows red `LIVE 1:02:03`; both show LIVE first then REC. Time from the output duration, polled every second.
- OBS open, websocket off or refused: gray `● OBS`, tooltip "Ligue o servidor WebSocket no OBS (Ferramentas › Configurações do WebSocket) pra ver REC e LIVE aqui."
- Click brings the OBS window to the front (restores it if minimized). The owner chose this over start/stop.
- Settings: a row in the Barra list like other widgets; no password field.

### v4 non-goals

- Starting or stopping recording or streaming from the bar.
- Mic volume, per-app mic mute, push-to-talk.
- Light theme.

### v4 left to the builder

- WebSocket client crate and reconnect pacing.
- Icon SVGs and the exact palette hex values.

## v5 — island, file tray, sound visualizer (owner, 2026-12-19)

The owner asked for "wow" ideas from similar apps (NotchNook and Alcove on the Mac notch, YASB and Zebar on Windows) and picked three: a Dynamic-Island-style notice, a file tray, and bars that dance with the music. Ships as 0.6.0.

### Approaches

- Island: the bar window already spans the taskbar from its left edge to the Start button, so the island grows inside that free space with CSS; the window is never resized. Resizing the window per frame was rejected (janky, fights the placement loop).
- Island vs Windows toasts: the owner picked "replace". The island is the only notice while a bar is on screen; when no bar is visible (fullscreen game, auto-hide taskbar) the Windows toast is used as today.
- Tray: the owner picked "keep a reference" (the file stays where it is, nothing is copied). A copy-to-app-folder tray was rejected by him.
- Visualizer: the owner picked real frequency bands (WASAPI loopback capture + FFT) over a single volume level (IAudioMeterInformation), accepting a little more CPU only while music plays.

### Island

- Triggers: a chat needs you / a chat finished (same `notify_waiting` / `notify_done` switches as today), OBS goes live, OBS starts recording, an update becomes available. Live/REC/update islands have no switch (builder's call).
- Look: a pill grows from the left end of the bar to fit its text (max about 420 logical px, never past the bar's right edge), taskbar-tall minus a small margin, graphite background with a thin accent ring. Content: a status dot or icon in the notice's color (waiting orange, done green, live red, update green) + bold title + one-line body with ellipsis. The widgets underneath fade out while it is open.
- Motion: springy grow (about 350 ms), holds 4 s (hover pauses the timer), shrinks back. `prefers-reduced-motion` turns it into a plain fade.
- Several notices queue and play one after another; a queue longer than 3 collapses into one island "N avisos" (builder's call).
- Click: chat notices open the chats panel; live/REC brings OBS to the front; update just dismisses (installing on a stray click would be rude). Right-click or a click on its edge dismisses.
- Sound: when "Com som" is on, the Windows default notification sound plays with the island.
- Which bars: every bar on screen shows the island (one per monitor), like toasts reach every screen today (builder's call).

### File tray

- Drop one or more files or folders anywhere on the bar. While dragging over it, the bar shows a drop island "Solte pra guardar" in the accent color.
- New widget `tray` (label "Bandeja"): a tray icon + count, hidden while empty. Click opens a panel listing the items: a file-type icon (folder, image, video, audio, document, archive, other; builder's call over the Windows shell icon), name, folder path in gray, a remove ×, and a "Limpar" footer button.
- Drag an item out of the panel to any app (Discord, Explorer, browser upload) as a real file drag; Explorer gets a copy, never a move (builder's call). Double-click opens the file with its default app.
- Stored in `%APPDATA%\taskbar\tray.json` as paths, newest first, at most 30 (oldest falls off). Items whose path no longer exists disappear when the list is loaded or the panel opens. Dropping a path already in the tray moves it to the top.

### Sound visualizer

- While music plays and the media widget is shown, the music note becomes 5 thin bars in `--accent-bar` that move with bass to treble. Paused or silent: the note comes back.
- Rust: loopback capture of the default output device, mono mix, 1024-sample FFT, 5 log-spaced bands (about 60–250, 250–500, 500–2k, 2k–6k, 6k–16k Hz), auto-gain from a slow rolling peak, fast attack and slow decay, sent to the bars as 5 values 0..1 about 30 times a second.
- Capture runs only while the visualizer is wanted (playing, media widget on, setting on, a bar visible); otherwise the thread holds no audio client. Default device change or capture error: restart after 2 s.
- Settings › Aparência gets a switch "Barrinhas no ritmo da música" (default on, config key `visualizer`).

### v5 non-goals

- Island for track changes, volume or mic changes.
- Copying files into the tray, sending or uploading tray files anywhere, syncing the tray between PCs.
- Visualizer for the microphone, or a bigger visualizer in the music panel.

### v5 left to the builder

- Drag-out crate (expected `tauri-plugin-drag`) and the drag preview image.
- FFT crate vs a hand-rolled radix-2, exact band edges and smoothing constants, the event rate.
- Island queue timing details and exact spring curve.
