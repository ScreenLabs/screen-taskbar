# Screen Taskbar — design

Date: 2026-12-18

## Intent

The owner saw a custom Windows taskbar on Twitter and wants an open-source one of his own. It is for him and the Screen staff/players who want it: a thin strip that shows what he glances at all day — the Screen network's online player count, CPU and RAM, and which of his Orca agent chats finished or need an answer — without opening anything.

Success: it sits above the Windows taskbar all day, never covers windows, costs almost no RAM, and the amber "esperando você" chip is the thing that tells him an agent needs him.

## Goals

- A 28px full-width strip docked directly above the native Windows taskbar on the primary monitor.
- Left side: one chip per relevant Orca agent chat (name + state); clicking a chip opens that chat in Orca.
- Right side: Screen logo + network-wide online count, CPU %, RAM used.
- Windows reserves the strip's space (AppBar), so maximized windows stop above it.
- Starts with Windows.
- Open source on GitHub under the `ScreenLabs` org, MIT license; built for the owner and the Screen crowd.

## Non-goals

- Replacing the Windows taskbar (app buttons, tray, start menu, clock stay native).
- Multi-monitor support (primary monitor only for v1).
- A polished installer, auto-update, or a settings UI. Config is a small file.
- Sound or Windows toast notifications.
- Other widgets (weather, stocks, media) for now.

## Anti-goals

- Heavy runtime: if the bar showing RAM uses 150 MB of RAM, it failed. This is why Electron and Compose Desktop are out. Owner accepted Tauri's realistic 50–100 MB total (WebView2 processes included); stay inside that: no blur/backdrop-filter, no constant repaints, update only changed DOM nodes.
- Covering windows or fighting the native taskbar (flicker, overlap, z-order glitches).
- Requiring the Orca user to configure hooks or tokens to see their chats.
- Breaking for staff who don't use Orca: the Orca side just stays empty.

## Approaches considered

1. **Own app in Tauri (chosen).** HTML/CSS UI so it can match the Twitter look (dark glass, rounded chips); Rust side does the Windows work (AppBar registration, CPU/RAM, Minecraft ping, running the Orca CLI). ~10 MB, low RAM, fully ours.
2. **Widgets for Zebar.** Fastest start, CPU/RAM built in, but everyone installs Zebar first, the project becomes a widget pack, and the Minecraft ping (raw TCP) can't run inside a web widget, so a helper process is needed anyway.
3. **Own app in C# WPF.** Native and solid, but matching the visual look costs more effort than HTML/CSS.

Rejected outright: Electron and Compose Desktop (RAM cost, see anti-goals). PowerToys has no custom bar capability.

The owner picked 1.

## Decided

### Layout (owner picked mockup "C")

```
[● Fazenda · esperando você] [● Bosses] [● Enchants] [✓ Picareta]      [S] 1.284 online │ CPU 19% │ RAM 30 GB
[                                  native Windows taskbar                                                 ]
```

- Strip: full width of the primary monitor, 28px tall, docked immediately above the native taskbar, dark translucent background (~`rgba(18,20,28,.82)`), 1px light top border.
- Chips: pill shape, a state dot, the chat title; the waiting chip also says "· esperando você".
- Right group: Screen icon (16px), count with a thousands dot (`1.284`) and "online", separator, `CPU 19%`, `RAM 30 GB`.
- Player-facing text is PT-BR.
- Reference mockup: `assets/2026-12-18-layout-mockups.html`, option C (the third one). Match its colors, chip shape and spacing; minimum text size 11px.

### Orca chips

- Source: `orca agent list --json` on the local host only (paired remote Orca servers are out of scope for v1) (Orca CLI; path in `ORCA_CLI_COMMAND` when available, else `orca` on PATH), polled every ~3 s. Fields used: `orcaSessionId`, `title`, `state`, `updatedAt`.
- States: `working` → blue dot; `waiting` or `blocked` → amber blinking dot + "esperando você" (both mean the agent needs a person); `done` → green ✓.
- Both `kind: chat` and `kind: terminal` agents get chips (a terminal Claude waiting for permission is the main "needs you" case). A terminal agent gets a new id after `/clear`; treat it as a new chip.
- Which chats show: every `working`, `waiting`, `blocked`; `done` only if it finished in the last 30 minutes (owner's proposal accepted as default). A done chip also disappears once the owner opens that chat.
- If Orca is not installed or the CLI fails, the left side is empty, silently.
- Click: opens that chat in Orca.

### Screen online

- Minecraft Server List Ping against `redescreen.com` (SRV `_minecraft._tcp.redescreen.com` → `porkin.redescreen.com:25565`), every 30 s. Shows `players.online`. Verified 2026-12-18: the ping returned 334 while Mango's network-wide online list returned 330 at the same moment, so the proxy ping is the network total and needs no token.
- If the ping fails, keep the last value dimmed; show `—` if there was never a value.
- Icon: the network's own server-list icon (owner's choice over a redrawn one). The ping response's `favicon` (64×64 PNG data URL) is used live, so an event icon change shows up in the bar; `assets/screen-icon.png` is a copy of today's icon, used until the first successful ping and whenever the ping never returned one.

### System

- CPU % and RAM used in integer GB, every 1 s.

### Behaviour

- Registered as a Windows AppBar on the bottom edge, so it reserves 28px above the taskbar.
- Starts with Windows (per-user autostart).
- Not shown in the taskbar/Alt-Tab itself.

## Left to the builder

- Tauri version, project layout, crate choices (`sysinfo` or raw Win32 for CPU/RAM, any MC ping crate or a hand-rolled one).
- How the AppBar coexists with an auto-hide taskbar, DPI scaling, and taskbar on a non-bottom edge (sensible defaults, document them).
- How "the owner opened the chat" is detected for dismissing done chips (e.g. state changes, a local "seen" set on click).
- How click-to-open works: the Orca CLI has no explicit "focus chat" command today (`orca agent show` gives the pane). Find the best available way (CLI, `orca://` URL, or at least bring Orca to front); if nothing opens the exact chat, say so.
- Config file location and format (Screen host, poll intervals, done-chip window).
- Chip overflow when there are many chats (truncate titles, then collapse into "+N").
- How the Orca CLI is spawned without flashing a console window.
- Build and release for GitHub (a zipped exe or Tauri's default bundle is fine).
