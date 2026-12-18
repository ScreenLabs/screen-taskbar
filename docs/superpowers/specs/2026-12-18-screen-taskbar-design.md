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
