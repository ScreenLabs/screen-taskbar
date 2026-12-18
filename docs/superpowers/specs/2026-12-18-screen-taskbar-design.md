# Screen Taskbar — design

Date: 2026-12-18

## Intent

The owner saw a custom Windows taskbar on Twitter and wants an open-source one of his own. It is for him and the Screen staff/players who want it: widgets drawn inside the Windows taskbar that show what he glances at all day — the Screen network's online player count, CPU and RAM, and which of his Orca agent chats finished or need an answer — without opening anything.

Success: it lives inside the taskbar's empty left area all day, never takes screen space from apps, never covers taskbar icons, costs almost no RAM, and the amber "esperando você" chip is the thing that tells him an agent needs him.

## Goals

- Revised 2026-12-18 after the owner saw the first strip running: no extra bar. The widgets sit **inside** the native taskbar, in its empty left area (mockup A: `assets/2026-12-18-in-taskbar-mockup.html`), on the primary monitor.
- Order, left to right: Orca (the waiting chat as a named chip, then counts per state as dots + numbers), Screen icon + online count + "online", CPU, RAM (label above value, two lines).
- Clicking the Orca group brings Orca to front; hovering it lists the chat names.
- No screen space is reserved: maximized windows are unaffected.
- Starts with Windows.
- Open source on GitHub under the `ScreenLabs` org, MIT license; built for the owner and the Screen crowd.

## Non-goals

- Replacing the Windows taskbar (app buttons, tray, start menu, clock stay native).
- Multi-monitor support (primary monitor only for v1).
- A polished installer, auto-update, or a settings UI. Config is a small file.
- Sound or Windows toast notifications.
- Other widgets (weather, stocks, media) for now. The owner turns off the native Widgets (weather) button himself (Settings › Personalização › Barra de tarefas › Widgets); Windows blocks changing it from the registry.

## Anti-goals

- Heavy runtime: if the bar showing RAM uses 150 MB of RAM, it failed. This is why Electron and Compose Desktop are out. Owner accepted Tauri's realistic 50–100 MB total (WebView2 processes included); stay inside that: no blur/backdrop-filter, no constant repaints, update only changed DOM nodes.
- Covering the taskbar's own icons, or fighting the native taskbar (flicker, z-order glitches). When the centered icons grow left, the widgets shrink or drop parts instead of overlapping.\n- Showing over a fullscreen game or presentation.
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
