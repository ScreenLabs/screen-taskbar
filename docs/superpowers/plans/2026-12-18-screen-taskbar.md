# Screen Taskbar Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Tauri widgets drawn inside the Windows taskbar's empty left area showing Orca agent status, Screen online count, CPU and RAM. (Revised 2026-12-18: was a separate strip above the taskbar; owner rejected it after seeing it run.)

**Architecture:** Rust owns all data and Windows work: four pollers (system, Screen ping, Orca CLI) push events to a vanilla-TS webview; a transparent topmost window is placed over the taskbar's left area, bounded by the Start button. Pure logic (varint/ping parsing, Orca chip filtering, config, unit conversion) lives in small modules with inline `#[cfg(test)]` unit tests; Win32 and UI are verified by running the app.

**Tech Stack:** Tauri 2, Rust stable (MSVC), `tokio`, `serde`/`serde_json`, `toml`, `sysinfo`, `hickory-resolver`, `windows` crate, `tauri-plugin-autostart`; frontend Vite + TypeScript, no framework.

**Spec:** `docs/superpowers/specs/2026-12-18-screen-taskbar-design.md` (mockup: `docs/superpowers/specs/assets/2026-12-18-layout-mockups.html`, option C).

## Global Constraints

- Source is comment-free (no `//`, `/* */`, doc comments) in Rust, TS and CSS.
- Commits: English Conventional Commits, no `Co-Authored-By` or any AI trailer.
- Player-facing text PT-BR: `online`, `esperando você`, `Sem título`, `CPU`, `RAM`.
- Widgets window: over the taskbar's left area on the primary monitor; left = taskbar left + 12px, height = taskbar height, right ≤ Start button left − 12px. Reserves no screen space.
- Hidden during fullscreen apps (`SHQueryUserNotificationState` = `QUNS_BUSY`, `QUNS_RUNNING_D3D_FULL_SCREEN`, `QUNS_PRESENTATION_MODE`) and when the taskbar is not on the bottom edge.
- Transparent background (text on the taskbar), text `#e8ecf5` 12px, labels 60% opacity, separators 1px `rgba(255,255,255,.14)` 20px; waiting pill `rgba(255,255,255,.08)`; no `backdrop-filter`, no glow shadows; minimum font size 11px.
- Dot colors: working `#4ea1ff`, waiting `#ffb02e` (blinking, 1.2s), done `#3ccf7a` with `✓`.
- Poll intervals: CPU/RAM 1 s, Orca 3 s, Screen 30 s. Done chips visible for 30 min.
- Screen host `redescreen.com` (SRV `_minecraft._tcp` → `porkin.redescreen.com:25565`); fallback port 25565.
- Orca CLI: config override, else env `ORCA_CLI_COMMAND`, else `orca`. Spawned with `CREATE_NO_WINDOW` (`0x08000000`), 5 s timeout. Local host only.
- RAM budget: whole app incl. WebView2 processes ≤ 100 MB private working set.
- Identifier `com.redescreen.taskbar`, product name `Screen Taskbar`, MIT license, owner `ScreenLabs`.
- Click on the Orca group: no Orca route opens a specific chat (`orca://` only has `pair`, `bot`, `skills`, `plugins`), so a click brings the `Orca.exe` window to front and marks every visible done chat seen.

## Review Focus

- Orca not installed / CLI errors / CLI prints non-JSON: left side empty, no console window flashes, no panic. Test in Task 4 (`parse_agents` on garbage returns empty).
- Screen ping fails after succeeding: last value stays, rendered dimmed; never-succeeded shows `—`. Test in Task 3 (`ScreenStatus::after_failure`).
- A chat that finished, was clicked (seen), then ran and finished again must reappear. Test in Task 4 (`seen_older_than_update_shows_again`).
- Display scaling 125/150% and taskbar size changes: widgets stay inside the taskbar, vertically centered, re-placed on change. Covered by Task 6 manual check and `widget_rect` tests.
- Many apps open: the centered taskbar icons grow left; widgets must never overlap the Start button. Covered by Task 6 `fit_width` test and Task 8 drop-order check.

---

## File Structure

```
package.json, vite.config.ts, tsconfig.json, index.html
src/main.ts            event wiring, initial snapshot
src/render.ts          DOM rendering + formatOnline/truncate/overflow
src/styles.css         in-taskbar look (mockup A)
public/screen-icon.png (copy of assets/screen-icon.png)
src-tauri/Cargo.toml, build.rs, tauri.conf.json, capabilities/default.json, icons/
src-tauri/src/main.rs  calls screen_taskbar_lib::run()
src-tauri/src/lib.rs   builder, state, pollers, commands
src-tauri/src/config.rs
src-tauri/src/mcping.rs
src-tauri/src/orca.rs
src-tauri/src/system.rs
src-tauri/src/placement.rs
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

### Task 6: Taskbar overlay placement and focus

**Files:** Modify `src-tauri/src/appbar.rs` (rename to `src-tauri/src/placement.rs`), keep `src-tauri/src/focus.rs`; Cargo feature `Win32_UI_Accessibility`, `Win32_System_Com`.

**Interfaces:**
- `pub fn scaled_height(logical: u32, scale: f64) -> i32` (kept, used for the 12px margins).
- `pub struct Rect { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }`
- `pub fn widget_rect(taskbar: Rect, start_left: Option<i32>, margin: i32) -> Option<Rect>`: `None` when the taskbar is not at the monitor bottom (`taskbar.top <= 0` or width < height) ; left = `taskbar.left + margin`, right = `start_left - margin` (or `taskbar.left + taskbar width / 3` when the Start button is unknown), top/bottom = taskbar's; `None` if right − left < 40.
- `pub fn taskbar_rect() -> Option<Rect>` (`ABM_GETTASKBARPOS`), `pub fn start_button_left() -> Option<i32>` (UI Automation: `FindWindowW("Shell_TrayWnd")` → `ElementFromHandle` → `FindFirst(TreeScope_Descendants, AutomationId == "StartButton")` → bounding rect left), `pub fn fullscreen_busy() -> bool` (`SHQueryUserNotificationState`).
- `pub fn place(raw: isize, rect: Rect)` (`SetWindowPos(HWND_TOPMOST, …, SWP_NOACTIVATE | SWP_SHOWWINDOW)`), `pub fn keep_on_top(raw: isize)` (`SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE`), `hide_from_alt_tab` kept; AppBar register/dock/undock removed.

- [ ] **Step 1: Failing tests** `widget_rect`: taskbar `(0,1032,1920,1080)`, start 800, margin 12 → `(12,1032,788,1080)`; start unknown → right `640`; taskbar on top `(0,0,1920,48)` → `None`; start 40 → `None`.
- [ ] **Step 2:** `cargo test --lib placement` → FAIL; implement; PASS.
- [ ] **Step 3:** In `lib.rs` setup: `hide_from_alt_tab`, then a loop every 500 ms: if `fullscreen_busy()` or `widget_rect` is `None` → hide; else `place` when the rect changed (Start button re-read every 2 s), otherwise `keep_on_top`. Emit `"width"` with the logical width so the UI can drop parts.
- [ ] **Step 4: Manual verify** (`npm run tauri dev`): widgets sit inside the taskbar left area, no extra strip, maximized windows unaffected; clicking the taskbar does not hide them; opening many apps never puts widgets over the Start button; a fullscreen game hides them.
- [ ] **Step 5:** `git commit -m "feat(placement): draw widgets inside the taskbar"`

---

### Task 7: Wiring pollers, commands, autostart

**Files:** Modify `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml`, `src-tauri/capabilities/default.json`.

**Interfaces:**
- Consumes: Tasks 2–6.
- Produces (events, payload JSON = serde of the types above): `"system"` → `SystemStats`; `"screen"` → `ScreenStatus`; `"orca"` → `Vec<Chip>` (emitted only when changed).
- Commands: `snapshot() -> Snapshot { system: Option<SystemStats>, screen: ScreenStatus, chips: Vec<Chip> }`; `open_orca()` → every visible `Done` chip goes into `seen` with its `updated_at_ms`, re-emit `"orca"`, then `focus::bring_orca_to_front()`.
- State: `Mutex<Snapshot>`, `Mutex<HashMap<String, i64>>` seen, `Config`.

- [ ] **Step 1:** Spawn three `tauri::async_runtime` loops with the config intervals; system sampler lives inside its loop; Screen loop updates `ScreenStatus` via `after_success`/`after_failure`; Orca loop: `fetch_agents_json` → `parse_agents` → `visible_chips(now, seen, done_window_mins*60_000)` (fetch error → empty list).
- [ ] **Step 2:** Register `tauri-plugin-autostart` (`MacosLauncher::LaunchAgent`, no args); on first run call `enable()` if not enabled. Add its permission to the capability.
- [ ] **Step 3: Verify:** `cargo test` all PASS; `npm run tauri dev`, devtools console `await window.__TAURI__.core.invoke("snapshot")` shows real CPU/RAM, Screen count, chips; rename `orca_cli = "nope"` in config → chips empty, no console window flash, no panic.
- [ ] **Step 4:** `git commit -m "feat: wire pollers and commands"`

---

### Task 8: In-taskbar UI (mockup A)

**Files:** `index.html`, `src/main.ts`, `src/render.ts`, `src/styles.css`, `public/screen-icon.png`.

**Interfaces:**
- Consumes: events `system`, `screen`, `orca`, `width`; commands `snapshot`, `open_orca`.
- `render.ts`: `formatOnline(n: number | null): string` (`pt-BR`, `null → "—"`), `truncate(title, max = 18)`, `orcaSummary(chips) -> { pill: Chip | null, waiting: number, working: number, done: number }` (pill = most recent waiting; `waiting` counts the others), `renderOrca`, `renderScreen` (swaps icon `src` to `status.favicon`), `renderSystem`, `applyFit(root)` hides parts in the drop order until `scrollWidth <= clientWidth`: pill → word "online" → RAM → CPU.

- [ ] **Step 1:** Markup/CSS per Global Constraints and mockup A (`docs/superpowers/specs/assets/2026-12-18-in-taskbar-mockup.html`): `#orca` (pill + dot counts, zero counts hidden, `title` attribute lists `Nome — estado` per chip), sep, `#screen` (icon 16px, bold count, dim `online`, 50% opacity when `stale`), sep, CPU and RAM as two-line meters (dim label 11px above semibold value 12px). Body and root transparent, vertically centered in the taskbar height.
- [ ] **Step 2:** `main.ts`: `snapshot` on load, `listen` the events, `#orca` click → `invoke("open_orca")`, `applyFit` on every render and on `width`/`resize`. `?demo` (dev only) renders 3 waiting, 5 working, 2 done.
- [ ] **Step 3: Verify:** `npm run build` passes; `npm run tauri dev` over the real taskbar: matches mockup A, text readable on the taskbar, amber dot blinks, click brings Orca to front and done count drops to zero, shrinking space (open many apps) drops parts in the stated order.
- [ ] **Step 4:** `git commit -m "feat(ui): render widgets inside the taskbar"`

---

### Task 9: Release build and budget check

**Files:** `README.md` (final build/run/config instructions, screenshot path optional), `.github` not needed.

- [ ] **Step 1:** `npm run tauri build` → NSIS installer under `src-tauri/target/release/bundle/nsis/`.
- [ ] **Step 2: RAM budget:** run the release exe 2 min, then in PowerShell sum private working set of `screen-taskbar.exe` and its `msedgewebview2.exe` children:
  `Get-CimInstance Win32_Process | ? { $_.Name -eq 'screen-taskbar.exe' -or ($_.Name -eq 'msedgewebview2.exe' -and $_.CommandLine -match 'com.redescreen.taskbar') } | % { (Get-Process -Id $_.ProcessId).PrivateMemorySize64 } | Measure -Sum`
  Expected: ≤ 100 MB. If above, report the number and the top process; do not tune blindly.
- [ ] **Step 3:** Reboot or sign out/in → widgets start by themselves (autostart).
- [ ] **Step 4:** `git commit -m "docs: build and usage instructions"`
