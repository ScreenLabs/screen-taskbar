# Screen Taskbar Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A 28px Tauri strip docked above the Windows taskbar showing Orca agent chips (left) and Screen online count, CPU and RAM (right).

**Architecture:** Rust owns all data and Windows work: four pollers (system, Screen ping, Orca CLI) push events to a vanilla-TS webview; an AppBar registration reserves the strip's space. Pure logic (varint/ping parsing, Orca chip filtering, config, unit conversion) lives in small modules with inline `#[cfg(test)]` unit tests; Win32 and UI are verified by running the app.

**Tech Stack:** Tauri 2, Rust stable (MSVC), `tokio`, `serde`/`serde_json`, `toml`, `sysinfo`, `hickory-resolver`, `windows` crate, `tauri-plugin-autostart`; frontend Vite + TypeScript, no framework.

**Spec:** `docs/superpowers/specs/2026-12-18-screen-taskbar-design.md` (mockup: `docs/superpowers/specs/assets/2026-12-18-layout-mockups.html`, option C).

## Global Constraints

- Source is comment-free (no `//`, `/* */`, doc comments) in Rust, TS and CSS.
- Commits: English Conventional Commits, no `Co-Authored-By` or any AI trailer.
- Player-facing text PT-BR: `online`, `esperando você`, `Sem título`, `CPU`, `RAM`.
- Strip height 28px (logical), full width of the primary monitor, bottom edge, above the native taskbar.
- Background `rgba(18,20,28,.82)`, 1px top border `rgba(255,255,255,.08)`; no `backdrop-filter`, no glow shadows; minimum font size 11px.
- Dot colors: working `#4ea1ff`, waiting `#ffb02e` (blinking, 1.2s), done `#3ccf7a` with `✓`.
- Poll intervals: CPU/RAM 1 s, Orca 3 s, Screen 30 s. Done chips visible for 30 min.
- Screen host `redescreen.com` (SRV `_minecraft._tcp` → `porkin.redescreen.com:25565`); fallback port 25565.
- Orca CLI: config override, else env `ORCA_CLI_COMMAND`, else `orca`. Spawned with `CREATE_NO_WINDOW` (`0x08000000`), 5 s timeout. Local host only.
- RAM budget: whole app incl. WebView2 processes ≤ 100 MB private working set.
- Identifier `com.redescreen.taskbar`, product name `Screen Taskbar`, MIT license, owner `ScreenLabs`.
- Click on a chip: no Orca route opens a specific chat (`orca://` only has `pair`, `bot`, `skills`, `plugins`), so a click brings the `Orca.exe` window to front and marks a done chip seen.

## Review Focus

- Orca not installed / CLI errors / CLI prints non-JSON: left side empty, no console window flashes, no panic. Test in Task 4 (`parse_agents` on garbage returns empty).
- Screen ping fails after succeeding: last value stays, rendered dimmed; never-succeeded shows `—`. Test in Task 3 (`ScreenStatus::after_failure`).
- A chat that finished, was clicked (seen), then ran and finished again must reappear. Test in Task 4 (`seen_older_than_update_shows_again`).
- Display scaling 125/150% and taskbar size changes: strip stays exactly above the taskbar, no gap/overlap. Covered by Task 6 manual check at two scale factors and `scaled_height` test.
- Many chats: chips never overflow into the right group; extras collapse into `+N`. Covered by Task 8 manual check with ≥ 12 chips (`?demo` mode).

---

## File Structure

```
package.json, vite.config.ts, tsconfig.json, index.html
src/main.ts            event wiring, initial snapshot
src/render.ts          DOM rendering + formatOnline/truncate/overflow
src/styles.css         strip look (mockup C)
public/screen-icon.png (copy of assets/screen-icon.png)
src-tauri/Cargo.toml, build.rs, tauri.conf.json, capabilities/default.json, icons/
src-tauri/src/main.rs  calls screen_taskbar_lib::run()
src-tauri/src/lib.rs   builder, state, pollers, commands
src-tauri/src/config.rs
src-tauri/src/mcping.rs
src-tauri/src/orca.rs
src-tauri/src/system.rs
src-tauri/src/appbar.rs
src-tauri/src/focus.rs
LICENSE, README.md
```

---

### Task 1: Toolchain and scaffold

**Files:**
- Create: everything under the File Structure except the module bodies; `LICENSE` (MIT, "Copyright (c) 2026 ScreenLabs"); `README.md` (PT-BR: what it is, how to build, config path).

**Interfaces:**
- Produces: `npm run tauri dev` / `npm run tauri build` work; lib crate name `screen_taskbar_lib`.

- [ ] **Step 1: Install toolchain**

Run: `winget install --id Rustlang.Rustup -e` then `winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"`; open a new shell; `rustup default stable-msvc`.
Expected: `cargo --version` and `rustc --version` print versions. WebView2 is already present (159.x).

- [ ] **Step 2: Scaffold**

Run: `npm create tauri-app@latest . -- --template vanilla-ts --manager npm --identifier com.redescreen.taskbar` (answer the prompts to match: name `screen-taskbar`), then `npm install`. Remove template demo code and comments.

- [ ] **Step 3: Window config in `src-tauri/tauri.conf.json`**

Single window `bar`: `decorations: false`, `transparent: true`, `alwaysOnTop: true`, `skipTaskbar: true`, `resizable: false`, `shadow: false`, `focus: false`, `visible: false`, `width: 800`, `height: 28`. Bundle targets `nsis`. Product name `Screen Taskbar`.

- [ ] **Step 4: Verify**

Run: `npm run tauri build -- --debug`
Expected: build succeeds, exe under `src-tauri/target/debug/`.

- [ ] **Step 5: Commit**

`git add -A && git commit -m "build: scaffold tauri app"`

---

### Task 2: Config

**Files:** Create `src-tauri/src/config.rs`.

**Interfaces:**
- Produces: `pub struct Config { pub screen_host: String, pub screen_poll_secs: u64, pub orca_poll_secs: u64, pub system_poll_secs: u64, pub done_window_mins: u64, pub orca_cli: Option<String> }` with `Default` = `"redescreen.com", 30, 3, 1, 30, None`, `#[serde(default)]`.
- `pub fn config_path() -> PathBuf` → `%APPDATA%\screen-taskbar\config.toml`.
- `pub fn load(path: &Path) -> Config`: missing file → write defaults, return defaults; unreadable/invalid TOML → defaults (do not overwrite the user's file).

- [ ] **Step 1: Failing tests** in `config.rs`:
  - `missing_file_gives_defaults_and_writes_it`: temp dir path → `load == Config::default()` and file now exists.
  - `partial_file_overrides_only_given_keys`: file `screen_poll_secs = 10` → `screen_poll_secs == 10`, `screen_host == "redescreen.com"`.
  - `invalid_toml_gives_defaults_and_keeps_file`: file `{{nope` → defaults, file content unchanged.
- [ ] **Step 2:** `cargo test config` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test config` → PASS.
- [ ] **Step 5:** `git commit -m "feat(config): load config with defaults"`

---

### Task 3: Minecraft ping

**Files:** Create `src-tauri/src/mcping.rs`.

**Interfaces:**
- `pub fn encode_varint(value: i32) -> Vec<u8>`
- `pub fn handshake_packet(host: &str, port: u16) -> Vec<u8>` (length-prefixed packet id 0, protocol 767, next state 1)
- `pub fn parse_online(json: &str) -> Option<u32>` (`players.online`)
- `pub fn parse_favicon(json: &str) -> Option<String>` (`favicon`, only if it starts with `data:image/png;base64,`)
- `pub async fn resolve(host: &str) -> (String, u16)` (SRV `_minecraft._tcp.<host>` via `hickory-resolver`, else `(host, 25565)`)
- `pub async fn ping_status(host: &str, timeout: Duration) -> anyhow::Result<(u32, Option<String>)>` (online, favicon) (handshake + status request `[0x01, 0x00]`, read varint length, packet id, string length, JSON)
- `#[derive(Clone, Serialize)] pub struct ScreenStatus { pub online: Option<u32>, pub stale: bool, pub favicon: Option<String> }` with `pub fn after_success(&self, n: u32, favicon: Option<String>) -> Self` (new favicon if `Some`, else keeps the previous one) and `pub fn after_failure(&self) -> Self` (keeps `online` and `favicon`, sets `stale: true`).

- [ ] **Step 1: Failing tests:**
  - `varint_known_values`: `0→[0x00]`, `300→[0xAC,0x02]`, `25565→[0xDD,0xC7,0x01]`, `-1→[0xFF,0xFF,0xFF,0xFF,0x0F]`.
  - `handshake_starts_with_length_and_id`: `handshake_packet("a",25565)[1] == 0x00` and `[0] as usize == len-1`.
  - `parse_online_reads_players`: `{"players":{"online":334,"max":2026}}` → `Some(334)`; `{"version":{}}` → `None`; `"x"` → `None`.
  - `parse_favicon_reads_data_url`: `{"favicon":"data:image/png;base64,AAAA"}` → `Some(..)`; `{"favicon":"http://x"}` and `{}` → `None`.
  - `failure_keeps_last_value`: `ScreenStatus::default().after_success(334, Some(f)).after_failure()` → `online: Some(334), stale: true, favicon: Some(f)`; `ScreenStatus::default().after_failure().online == None`.
  - `success_without_favicon_keeps_previous`: `after_success(1, Some(f)).after_success(2, None).favicon == Some(f)`.
  - `#[ignore] live_ping_redescreen`: `ping_status("redescreen.com", 5s)` → `Ok((n, Some(_)))` with `n > 0`.
- [ ] **Step 2:** `cargo test mcping` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test mcping` PASS, then `cargo test mcping -- --ignored` PASS (prints a number near the Mango count).
- [ ] **Step 5:** `git commit -m "feat(screen): ping network online count"`

---

### Task 4: Orca chips

**Files:** Create `src-tauri/src/orca.rs`.

**Interfaces:**
- `#[derive(Clone, Copy, PartialEq, Eq, Serialize)] #[serde(rename_all = "lowercase")] pub enum ChipState { Waiting, Working, Done }`
- `pub struct Agent { pub id: String, pub title: String, pub state: ChipState, pub updated_at_ms: i64 }`
- `pub fn parse_agents(json: &str) -> Vec<Agent>`: reads `result.agents[]` fields `orcaSessionId`, `title`, `state`, `updatedAt`; `working→Working`, `waiting|blocked→Waiting`, `done→Done`, anything else skipped; agents without `orcaSessionId` skipped; any parse error → empty.
- `#[derive(Clone, PartialEq, Serialize)] pub struct Chip { pub id: String, pub title: String, pub state: ChipState, pub updated_at_ms: i64 }`
- `pub fn visible_chips(agents: &[Agent], now_ms: i64, seen: &HashMap<String, i64>, done_window_ms: i64) -> Vec<Chip>`: Waiting/Working always; Done only if `now_ms - updated_at_ms <= done_window_ms` and not `seen[id] >= updated_at_ms`. Empty title → `"Sem título"`. Order: Waiting, Working, Done; within a group `updated_at_ms` desc.
- `pub fn resolve_cli(config_override: Option<&str>) -> String` (override, else `ORCA_CLI_COMMAND`, else `"orca"`).
- `pub async fn fetch_agents_json(cli: &str) -> anyhow::Result<String>`: `tokio::process::Command` with `.creation_flags(0x08000000)`, args `agent list --json`, 5 s timeout.

- [ ] **Step 1: Failing tests** (fixture string mirroring real output: one `chat` working, one `terminal` blocked, one done 10 min ago, one done 2 h ago, one with state `"idle"`, one missing `orcaSessionId`):
  - `parses_and_maps_states`: 4 agents; blocked → `Waiting`.
  - `garbage_gives_empty`: `parse_agents("not json")` and `parse_agents("{}")` → empty.
  - `old_done_hidden`: 2 h done absent from `visible_chips(..., 30*60_000)`.
  - `seen_done_hidden`: seen `{id: updated_at}` hides that done chip.
  - `seen_older_than_update_shows_again`: seen `{id: updated_at - 1}` keeps it.
  - `waiting_first_then_working_then_done`.
  - `empty_title_becomes_sem_titulo`.
- [ ] **Step 2:** `cargo test orca` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test orca` → PASS.
- [ ] **Step 5:** `git commit -m "feat(orca): build chips from agent list"`

---

### Task 5: System stats

**Files:** Create `src-tauri/src/system.rs`.

**Interfaces:**
- `#[derive(Clone, PartialEq, Serialize)] pub struct SystemStats { pub cpu_percent: u8, pub ram_used_gb: u32 }`
- `pub fn bytes_to_gb(bytes: u64) -> u32` (rounded, 1024³)
- `pub fn cpu_to_percent(usage: f32) -> u8` (rounded, clamped 0..=100)
- `pub struct SystemSampler` with `pub fn new() -> Self` and `pub fn sample(&mut self) -> SystemStats` using `sysinfo` (`refresh_cpu_usage`, `refresh_memory`, global CPU usage, `used_memory`).

- [ ] **Step 1: Failing tests:** `bytes_to_gb(32_212_254_720) == 30`, `bytes_to_gb(0) == 0`; `cpu_to_percent(19.4) == 19`, `cpu_to_percent(100.7) == 100`, `cpu_to_percent(-1.0) == 0`.
- [ ] **Step 2:** `cargo test system` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test system` → PASS.
- [ ] **Step 5:** `git commit -m "feat(system): sample cpu and ram"`

---

### Task 6: AppBar docking and focus

**Files:** Create `src-tauri/src/appbar.rs`, `src-tauri/src/focus.rs`.

**Interfaces:**
- `pub fn scaled_height(logical: u32, scale: f64) -> i32` (rounded).
- `pub fn dock_bottom(hwnd: HWND, height_px: i32) -> windows::core::Result<RECT>`: first call `ABM_NEW` (callback message `WM_APP + 1`); each call: primary monitor rect (`MonitorFromPoint((0,0), MONITOR_DEFAULTTOPRIMARY)` + `GetMonitorInfoW`), `uEdge = ABE_BOTTOM`, rect = full monitor width, `top = bottom - height`; `ABM_QUERYPOS`, then `top = rc.bottom - height_px`; `ABM_SETPOS`; `SetWindowPos(HWND_TOPMOST, rect, SWP_NOACTIVATE)`. Returns the final rect.
- `pub fn undock(hwnd: HWND)` (`ABM_REMOVE`).
- `pub fn hide_from_alt_tab(hwnd: HWND)` (add `WS_EX_TOOLWINDOW`, remove `WS_EX_APPWINDOW`).
- `focus.rs`: `pub fn bring_orca_to_front() -> bool`: `EnumWindows`, visible top-level windows with non-empty title whose process image file name (`QueryFullProcessImageNameW`) ends with `\Orca.exe` (case-insensitive); `ShowWindow(SW_RESTORE)` if iconic, `SetForegroundWindow`.

- [ ] **Step 1: Failing test:** `scaled_height(28, 1.0) == 28`, `scaled_height(28, 1.25) == 35`, `scaled_height(28, 1.5) == 42`.
- [ ] **Step 2:** `cargo test appbar` → FAIL; implement `scaled_height`; PASS.
- [ ] **Step 3:** Implement docking + focus (Win32, no unit tests). In `lib.rs` setup: get `bar` window HWND, `hide_from_alt_tab`, `dock_bottom(hwnd, scaled_height(28, scale))`, show window; re-dock on `WindowEvent::ScaleFactorChanged` and every 2 s when the primary monitor rect or the returned rect changed; `undock` on exit.
- [ ] **Step 4: Manual verify** with `npm run tauri dev`: strip sits flush above the taskbar on the primary monitor; maximizing Notepad stops above the strip; strip absent from Alt-Tab and taskbar. Change display scale 100% → 125%: strip re-docks without gap/overlap. Report results.
- [ ] **Step 5:** `git commit -m "feat(appbar): dock strip above the taskbar"`

---

### Task 7: Wiring pollers, commands, autostart

**Files:** Modify `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml`, `src-tauri/capabilities/default.json`.

**Interfaces:**
- Consumes: Tasks 2–6.
- Produces (events, payload JSON = serde of the types above): `"system"` → `SystemStats`; `"screen"` → `ScreenStatus`; `"orca"` → `Vec<Chip>` (emitted only when changed).
- Commands: `snapshot() -> Snapshot { system: Option<SystemStats>, screen: ScreenStatus, chips: Vec<Chip> }`; `open_chip(id: String, state: ChipState, updated_at_ms: i64)` → if `Done`, `seen.insert(id, updated_at_ms)` and re-emit `"orca"`; then `focus::bring_orca_to_front()`.
- State: `Mutex<Snapshot>`, `Mutex<HashMap<String, i64>>` seen, `Config`.

- [ ] **Step 1:** Spawn three `tauri::async_runtime` loops with the config intervals; system sampler lives inside its loop; Screen loop updates `ScreenStatus` via `after_success`/`after_failure`; Orca loop: `fetch_agents_json` → `parse_agents` → `visible_chips(now, seen, done_window_mins*60_000)` (fetch error → empty list).
- [ ] **Step 2:** Register `tauri-plugin-autostart` (`MacosLauncher::LaunchAgent`, no args); on first run call `enable()` if not enabled. Add its permission to the capability.
- [ ] **Step 3: Verify:** `cargo test` all PASS; `npm run tauri dev`, devtools console `await window.__TAURI__.core.invoke("snapshot")` shows real CPU/RAM, Screen count, chips; rename `orca_cli = "nope"` in config → chips empty, no console window flash, no panic.
- [ ] **Step 4:** `git commit -m "feat: wire pollers and commands"`

---

### Task 8: Strip UI (mockup C)

**Files:** `index.html`, `src/main.ts`, `src/render.ts`, `src/styles.css`; copy `assets/screen-icon.png` to `public/`. Icon markup: `<img id="screen-icon" src="screen-icon.png" width="16" height="16">`, smooth downscale (default `image-rendering`); `renderScreen` sets `src` to `status.favicon` when present and different from the current one.

**Interfaces:**
- Consumes: events and commands from Task 7.
- `render.ts`: `formatOnline(n: number | null): string` (`Intl.NumberFormat("pt-BR")`, `1284 → "1.284"`, `null → "—"`); `truncate(title: string, max = 18): string` (ellipsis `…`); `renderChips(el, chips)`, `renderScreen(el, status)`, `renderSystem(el, stats)` update only changed text/attributes; `fitChips(container)` hides trailing chips that overflow and shows a `+N` chip.

- [ ] **Step 1:** Markup/CSS per Global Constraints and mockup C: left `#chips`, right `#screen` (icon 16px, bold count, dim `online`, dimmed whole group when `stale`), separator, `CPU 19%`, `RAM 30 GB`. Font `"Segoe UI Variable", "Segoe UI", sans-serif` 12px; chip 11px+, pill, `rgba(255,255,255,.07)`; waiting chip text `Nome · esperando você`; done chip `Nome ✓`. Body transparent, strip fills window.
- [ ] **Step 2:** `main.ts`: `invoke("snapshot")` on load, then `listen` the three events; chip click → `invoke("open_chip", {id, state, updatedAtMs})`. `?demo` query (dev only) renders 14 fake chips for the overflow check.
- [ ] **Step 3: Verify:** `npm run build` (tsc + vite) passes; `npm run tauri dev`: compare side by side with option C of the mockup; with `?demo` chips end in `+N` and never touch the right group; Screen count matches `cargo test mcping -- --ignored` order of magnitude; amber chip blinks; clicking a done chip brings Orca to front and the chip disappears.
- [ ] **Step 4:** `git commit -m "feat(ui): render strip like mockup c"`

---

### Task 9: Release build and budget check

**Files:** `README.md` (final build/run/config instructions, screenshot path optional), `.github` not needed.

- [ ] **Step 1:** `npm run tauri build` → NSIS installer under `src-tauri/target/release/bundle/nsis/`.
- [ ] **Step 2: RAM budget:** run the release exe 2 min, then in PowerShell sum private working set of `screen-taskbar.exe` and its `msedgewebview2.exe` children:
  `Get-CimInstance Win32_Process | ? { $_.Name -eq 'screen-taskbar.exe' -or ($_.Name -eq 'msedgewebview2.exe' -and $_.CommandLine -match 'com.redescreen.taskbar') } | % { (Get-Process -Id $_.ProcessId).PrivateMemorySize64 } | Measure -Sum`
  Expected: ≤ 100 MB. If above, report the number and the top process; do not tune blindly.
- [ ] **Step 3:** Reboot or sign out/in → strip starts by itself (autostart).
- [ ] **Step 4:** `git commit -m "docs: build and usage instructions"`
