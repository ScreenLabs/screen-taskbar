# Screen Taskbar v3 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A bar on every taskbar, a settings panel (widgets on/off and order, monitors, compact mode, per-type notifications with sound, autostart), and two new readings: GPU usage and network speed.

**Architecture:** The `bar` window becomes `"create": false`; one placement thread enumerates taskbars (`Shell_TrayWnd` + every `Shell_SecondaryTrayWnd`) every 500 ms and creates/destroys one bar window per taskbar, labelled `bar-<taskbar hwnd>`. Pollers stay single and `emit` to every window. The settings panel is a fourth `PanelKind` in the existing on-demand flyout; it reads and writes the whole `Config` through two commands and every bar re-renders on the `settings` event. GPU comes from PDH counters, network from `GetIfTable2` hardware interfaces, both sampled in the existing system poller.

**Tech Stack:** Tauri 2, Rust 2024, windows 0.101, sysinfo 0.40, vanilla TS + Vite, vitest.

**Spec:** `docs/superpowers/specs/2026-12-18-screen-taskbar-design.md`, section "v3 — every monitor, settings panel, GPU and network" (v3 wins over earlier sections).

## Global Constraints

- Source is comment-free (no `//`, no doc comments) in Rust, TS and CSS.
- Commits: English Conventional Commits, no `Co-Authored-By` or any AI trailer (Screen house rule overrides the harness).
- Every user-facing string is PT-BR with accents.
- Numbers in the bar use `font-variant-numeric: tabular-nums` and a fixed `min-width`, so the bar never jitters (owner complaint in v2).
- Release version `0.3.0` in `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`; no tag or publish until the owner tests the installed build.
- Rust tests: `export PATH="/c/Users/Usuário/.cargo/bin:$PATH"; cd src-tauri && CARGO_TARGET_DIR=target/test cargo test --lib` (bash). TS: `npm test`. Build check: `npm run build` and `cargo check` in `src-tauri`.
- Widget names (config and TS): `orca`, `screen`, `system`, `gpu`, `network`, `media`. Default order exactly that.
- Drop order when space is short: `#orca-done`, `#media-title`, `#net`, `#online-word`, `#gpu-meter`, `#orca-working`, `#media`, `#ram-meter`, `#cpu-meter`. Fixed whatever the user's order.

## Review Focus

- A monitor placed above or left of the primary (negative coordinates): its bar must still be placed; `widget_rect` must compare against the monitor's top, not 0. Test in Task 5.
- Unplugging a monitor while its bar or a panel anchored on it is open: the bar window is destroyed, the panel closes, nothing panics on a missing window. Test of the reconcile function in Task 5; panel closing checked live.
- A hand-edited `config.toml` with an unknown widget, a duplicated one, or a missing one in `order`: loads with every widget exactly once. Test in Task 1.
- Network counters wrapping or resetting (adapter reconnect makes the new counter smaller than the old): rate is 0, never a huge number. Test in Task 2.
- GPU counters missing (no instances, remote session): the reading is `None` and the GPU meter hides, never `0%` forever or an error. Test in Task 3.

---

### Task 1: Config v3

**Files:**
- Modify: `src-tauri/src/config.rs`

**Interfaces:**
- Produces:
  - `#[serde(rename_all = "lowercase")] pub enum Widget { Orca, Screen, System, Gpu, Network, Media }` with `pub const ALL: [Widget; 6]` in default order; `Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug`.
  - `#[serde(rename_all = "lowercase")] pub enum Monitors { All, Primary }`, default `All`.
  - `Show` gains `gpu: bool, network: bool` (default true); serialized camelCase is not needed (all one word).
  - `Config` gains `order: Vec<Widget>`, `monitors: Monitors`, `compact: bool` (false), `notify_waiting: bool` (true), `notify_done: bool` (true), `notify_sound: bool` (false). The field `notifications` stays only as `Option<bool>` with `#[serde(skip_serializing)]`, used for migration. Table fields (`show`) stay last so TOML serializes.
  - `pub fn normalize_order(order: &[Widget]) -> Vec<Widget>`: keeps first occurrence of each, appends missing ones in `ALL` order.
  - `load` applies migration (`notifications == Some(false)` sets both notify flags false, then clears it) and `normalize_order`. Unknown widget names must not fail the whole file: deserialize `order` through a helper that skips unknown strings (`Vec<String>` then `filter_map`).

- [ ] **Step 1: Write the failing tests** in `config.rs` tests module:

```rust
#[test]
fn defaults_v3() {
    let config = Config::default();
    assert_eq!(config.order, Widget::ALL.to_vec());
    assert_eq!(config.monitors, Monitors::All);
    assert!(!config.compact);
    assert!(config.notify_waiting && config.notify_done && !config.notify_sound);
    assert!(config.show.gpu && config.show.network);
}

#[test]
fn old_notifications_off_migrates() {
    let path = temp_file("config.toml");
    fs::write(&path, "notifications = false\n").unwrap();
    let config = load(&path);
    assert!(!config.notify_waiting && !config.notify_done);
}

#[test]
fn order_is_repaired() {
    let path = temp_file("config.toml");
    fs::write(&path, "order = [\"media\", \"bogus\", \"media\", \"orca\"]\n").unwrap();
    let config = load(&path);
    assert_eq!(config.order, vec![Widget::Media, Widget::Orca, Widget::Screen, Widget::System, Widget::Gpu, Widget::Network]);
}

#[test]
fn monitors_primary_round_trips() {
    let path = temp_file("config.toml");
    let mut config = Config::default();
    config.monitors = Monitors::Primary;
    config.compact = true;
    config.order = vec![Widget::Network, Widget::Orca, Widget::Screen, Widget::System, Widget::Gpu, Widget::Media];
    save(&path, &config).unwrap();
    assert_eq!(load(&path), config);
}
```

Update the existing `defaults_show_everything`, `partial_show_keeps_others` and `save_round_trips` to the new `Show` shape and to `notify_*` instead of `notifications`.

- [ ] **Step 2: Run** the Rust tests. Expected: compile errors / FAIL on the new names.
- [ ] **Step 3: Implement** the types and `load` changes above. Fix the compile errors in `lib.rs` minimally (`current.notifications` becomes `current.notify_waiting || current.notify_done`; menu item toggles both) — Task 4 replaces this.
- [ ] **Step 4: Run** the Rust tests. Expected: all pass.
- [ ] **Step 5: Commit** `feat(config): widget order, monitors, compact and per-type notices`.

### Task 2: Network speed

**Files:**
- Create: `src-tauri/src/network.rs`
- Modify: `src-tauri/Cargo.toml` (windows features `Win32_NetworkManagement_IpHelper`, `Win32_NetworkManagement_Ndis`, `Win32_Networking_WinSock`), `src-tauri/src/lib.rs` (`mod network;`)

**Interfaces:**
- Produces:
  - `#[derive(Debug, Clone, Copy, PartialEq, Serialize)] #[serde(rename_all = "camelCase")] pub struct NetRate { pub down_bps: u64, pub up_bps: u64 }` (bytes per second).
  - `pub fn rate(previous: (u64, u64), next: (u64, u64), elapsed_ms: u64) -> NetRate` — per direction `next.saturating_sub(previous) * 1000 / elapsed_ms`; a counter that went down gives 0; `elapsed_ms == 0` gives 0.
  - `pub fn totals() -> Option<(u64, u64)>` — `GetIfTable2`, sums `InOctets`/`OutOctets` of rows with `InterfaceAndOperStatusFlags` hardware-interface bit set and `OperStatus == IfOperStatusUp`, skipping loopback type; `FreeMibTable` after. `None` when the call fails.
  - `pub struct NetSampler { last: Option<((u64, u64), Instant)> }` with `new()` and `sample(&mut self) -> Option<NetRate>` (first call primes and returns `None`).

- [ ] **Step 1: Write failing tests**

```rust
#[test]
fn rate_per_second() {
    assert_eq!(rate((1_000, 500), (3_000, 1_500), 1_000), NetRate { down_bps: 2_000, up_bps: 1_000 });
    assert_eq!(rate((0, 0), (1_000, 0), 500), NetRate { down_bps: 2_000, up_bps: 0 });
}

#[test]
fn counter_reset_gives_zero() {
    assert_eq!(rate((5_000, 5_000), (10, 10), 1_000), NetRate { down_bps: 0, up_bps: 0 });
}

#[test]
fn zero_elapsed_gives_zero() {
    assert_eq!(rate((0, 0), (1_000, 1_000), 0), NetRate { down_bps: 0, up_bps: 0 });
}

#[test]
#[ignore]
fn live_totals() {
    let (down, up) = totals().expect("GetIfTable2");
    assert!(down > 0 && up > 0);
}
```

- [ ] **Step 2: Run** `cargo test --lib network`. Expected: FAIL (module missing).
- [ ] **Step 3: Implement** `network.rs` as above.
- [ ] **Step 4: Run** `cargo test --lib network` and `cargo test --lib live_totals -- --ignored`. Expected: PASS both.
- [ ] **Step 5: Commit** `feat(system): network speed from hardware adapters`.

### Task 3: GPU usage

**Files:**
- Create: `src-tauri/src/gpu.rs`
- Modify: `src-tauri/Cargo.toml` (feature `Win32_System_Performance`), `src-tauri/src/lib.rs` (`mod gpu;`)

**Interfaces:**
- Produces:
  - `pub fn engine_key(instance: &str) -> Option<&str>` — instance names look like `pid_1234_luid_0x00000000_0x0000C3F1_phys_0_eng_3_engtype_3D`; the key is the substring from `luid_` up to (not including) `_engtype`, so all processes of one engine share it. `None` when `luid_` is absent.
  - `pub fn busiest_engine(samples: &[(String, f64)]) -> Option<u8>` — sums values per `engine_key`, takes the max, rounds, clamps 0–100. Empty input or no valid key gives `None`.
  - `pub struct GpuSampler` with `new() -> Option<Self>` (PDH query + `PdhAddEnglishCounterW("\\GPU Engine(*)\\Utilization Percentage")` + first `PdhCollectQueryData`) and `sample(&mut self) -> Option<u8>` (collect, `PdhGetFormattedCounterArrayW` with `PDH_FMT_DOUBLE`, two-call size pattern, feed `busiest_engine`). Close the query in `Drop`.

- [ ] **Step 1: Write failing tests**

```rust
const A: &str = "pid_10_luid_0x00000000_0x0000C3F1_phys_0_eng_0_engtype_3D";
const B: &str = "pid_20_luid_0x00000000_0x0000C3F1_phys_0_eng_0_engtype_3D";
const C: &str = "pid_20_luid_0x00000000_0x0000C3F1_phys_0_eng_3_engtype_VideoDecode";

#[test]
fn key_groups_processes_of_one_engine() {
    assert_eq!(engine_key(A), engine_key(B));
    assert_ne!(engine_key(A), engine_key(C));
    assert_eq!(engine_key("garbage"), None);
}

#[test]
fn busiest_engine_sums_processes() {
    let samples = vec![(A.to_string(), 20.4), (B.to_string(), 14.0), (C.to_string(), 50.0)];
    assert_eq!(busiest_engine(&samples), Some(50));
    let samples = vec![(A.to_string(), 40.0), (B.to_string(), 30.2), (C.to_string(), 50.0)];
    assert_eq!(busiest_engine(&samples), Some(70));
}

#[test]
fn clamps_and_handles_empty() {
    assert_eq!(busiest_engine(&[(A.to_string(), 80.0), (B.to_string(), 70.0)]), Some(100));
    assert_eq!(busiest_engine(&[]), None);
    assert_eq!(busiest_engine(&[("x".to_string(), 5.0)]), None);
}

#[test]
#[ignore]
fn live_gpu() {
    let mut sampler = GpuSampler::new().expect("pdh");
    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert!(sampler.sample().is_some());
}
```

- [ ] **Step 2: Run** `cargo test --lib gpu`. Expected: FAIL (module missing).
- [ ] **Step 3: Implement** `gpu.rs`.
- [ ] **Step 4: Run** `cargo test --lib gpu` and `cargo test --lib live_gpu -- --ignored`. Expected: PASS both.
- [ ] **Step 5: Commit** `feat(system): gpu usage from performance counters`.

### Task 4: Backend wiring — readings, notices, settings commands

**Files:**
- Modify: `src-tauri/src/system.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/orca.rs`

**Interfaces:**
- Consumes: Task 1 `Config`, `Widget`, `Monitors`; Task 2 `NetSampler`, `NetRate`; Task 3 `GpuSampler`.
- Produces:
  - `SystemStats` gains `gpu_percent: Option<u8>` and `net: Option<NetRate>` (JSON `gpuPercent`, `net: {downBps, upBps}`).
  - `pub fn wanted_notices(notices: Vec<Notice>, waiting: bool, done: bool) -> Vec<Notice>` in `orca.rs` — keeps `NoticeKind::Waiting` only when `waiting`, `NoticeKind::Done` only when `done` (use the real variant names in `orca.rs`).
  - `#[derive(Clone, Serialize)] #[serde(rename_all = "camelCase")] pub struct BarSettings { show: Show, order: Vec<Widget>, compact: bool }` built by `fn bar_settings(config: &Config) -> BarSettings`; `Snapshot.show` is replaced by `Snapshot.settings: BarSettings`; the `settings` event carries `BarSettings`.
  - Commands `get_settings() -> Config` and `set_settings(app, config: Config) -> Config`: normalizes order, saves, stores in `State.settings`, applies autostart when it changed, updates `Snapshot.settings`, emits `settings` (`BarSettings`) to all windows and `config` (`Config`) to `panel`, returns the stored config. `Config` must derive `Serialize`/`Deserialize` with serde field names in snake_case as stored (TS uses the same snake_case keys for it).
  - The system poller: samples CPU/RAM only when `show.system`, GPU only when `show.gpu` (create `GpuSampler` lazily, drop it when hidden), network only when `show.network` (reset `NetSampler` when hidden); emits `system` when any of the three is shown.
  - Notification: `notify(app, notices, sound: bool)` sets `.sound("Default")` when `sound`; the Orca poller filters with `wanted_notices(notices, current.notify_waiting, current.notify_done)`.

- [ ] **Step 1: Write failing tests**: in `orca.rs`

```rust
#[test]
fn notices_filtered_by_type() {
    let notices = vec![
        Notice { kind: NoticeKind::Waiting, title: "a precisa de você".into(), body: String::new() },
        Notice { kind: NoticeKind::Done, title: "b terminou".into(), body: String::new() },
    ];
    assert_eq!(wanted_notices(notices.clone(), true, false).len(), 1);
    assert_eq!(wanted_notices(notices.clone(), false, true)[0].title, "b terminou");
    assert!(wanted_notices(notices, false, false).is_empty());
}
```

(adjust field names to the real `Notice` struct) and in `lib.rs` a `#[cfg(test)] mod tests` with

```rust
#[test]
fn bar_settings_carries_order_and_compact() {
    let mut config = Config::default();
    config.compact = true;
    config.show.gpu = false;
    let bar = bar_settings(&config);
    assert!(bar.compact && !bar.show.gpu);
    assert_eq!(bar.order, config::Widget::ALL.to_vec());
}
```

- [ ] **Step 2: Run** the Rust tests. Expected: FAIL (missing functions).
- [ ] **Step 3: Implement** the Interfaces above. Register `get_settings`, `set_settings` in `generate_handler!`. Keep the v2 menu compiling for now (Task 7 replaces it).
- [ ] **Step 4: Run** Rust tests and `cargo check`. Expected: PASS, no warnings about unused code from Tasks 2–3.
- [ ] **Step 5: Commit** `feat(settings): settings commands, gpu and network readings, notice filters`.

### Task 5: A bar on every taskbar

**Files:**
- Modify: `src-tauri/src/placement.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/panel.rs`, `src-tauri/tauri.conf.json` (bar `"create": false`), `src-tauri/capabilities/default.json` (`"windows": ["bar-*", "panel"]`)

**Interfaces:**
- Consumes: Task 1 `Monitors`.
- Produces:
  - `pub fn widget_rect(taskbar: Rect, monitor: Rect, start_left: Option<i32>, margin: i32) -> Option<Rect>` — "taskbar on top" is now `taskbar.top <= monitor.top`; rest unchanged.
  - `pub fn covers(window: Rect, monitor: Rect) -> bool` — window rect contains the monitor rect.
  - `pub struct Taskbar { pub hwnd: isize, pub rect: Rect, pub monitor: Rect, pub primary: bool }` and `pub fn taskbars(monitors: Monitors) -> Vec<Taskbar>` — `FindWindowW("Shell_TrayWnd")` plus a `FindWindowExW` loop over `Shell_SecondaryTrayWnd` (skipped for `Primary`), rect via `GetWindowRect`, monitor via `MonitorFromWindow` + `GetMonitorInfoW` (`rcMonitor`); invisible taskbars skipped.
  - `pub fn fullscreen_on(monitor: Rect) -> bool` — foreground window (not `Progman`/`WorkerW`/`Shell_TrayWnd`/`Shell_SecondaryTrayWnd` class) whose `GetWindowRect` `covers` the monitor.
  - `StartButton::left(&self, tray: isize) -> Option<i32>` — UIA lookup under that tray hwnd, cache keyed by tray hwnd (`RefCell<HashMap<isize, IUIAutomationElement>>`).
  - `own_by_taskbar(raw: isize, tray: isize)`.
  - `pub fn bar_label(tray: isize) -> String` = `format!("bar-{tray}")`.
  - `pub fn reconcile(existing: &[String], wanted: &[String]) -> (Vec<String>, Vec<String>)` — (to create, to destroy), each sorted.
  - `start_placement(app)`: one std thread, every 500 ms: `taskbars(settings.monitors)`, `reconcile` against current `bar-*` windows; creates missing ones on the main thread (`app.run_on_main_thread`, `WebviewWindowBuilder::from_config` with the `bar` config cloned and `label` replaced), then `prepare_window` + `own_by_taskbar`; destroys extra ones (if the open panel's anchor bar is destroyed, call `hide_panel_window`); places each bar with `widget_rect` hidden when `fullscreen_on(monitor)` or auto-hide. Per-bar last placed rect kept in a `HashMap<String, Rect>`.
  - `PanelRuntime` gains `anchor_bar: String`. `toggle_panel(window: WebviewWindow, …)` and `show_menu(window: WebviewWindow, …)` use the calling bar; `panel_height` positions against `anchor_bar` and that bar's monitor (`current_monitor()`). Opening from another bar while a panel is open re-anchors and re-shows.

- [ ] **Step 1: Write failing tests** in `placement.rs`:

```rust
const PRIMARY: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
const ABOVE: Rect = Rect { left: 0, top: -1080, right: 1920, bottom: 0 };

#[test]
fn monitor_above_primary_still_places() {
    let taskbar = Rect { left: 0, top: -48, right: 1920, bottom: 0 };
    assert_eq!(widget_rect(taskbar, ABOVE, Some(800), 12), Some(Rect { left: 12, top: -48, right: 788, bottom: 0 }));
}

#[test]
fn secondary_left_monitor_places() {
    let monitor = Rect { left: -1920, top: 0, right: 0, bottom: 1080 };
    let taskbar = Rect { left: -1920, top: 1032, right: 0, bottom: 1080 };
    assert_eq!(widget_rect(taskbar, monitor, Some(-1312), 12), Some(Rect { left: -1908, top: 1032, right: -1324, bottom: 1080 }));
}

#[test]
fn covers_needs_whole_monitor() {
    assert!(covers(PRIMARY, PRIMARY));
    assert!(covers(Rect { left: -8, top: -8, right: 1928, bottom: 1088 }, PRIMARY));
    assert!(!covers(Rect { left: 0, top: 0, right: 1920, bottom: 1032 }, PRIMARY));
}

#[test]
fn reconcile_creates_and_destroys() {
    let existing = vec!["bar-1".to_string(), "bar-2".to_string()];
    let wanted = vec!["bar-2".to_string(), "bar-3".to_string()];
    assert_eq!(reconcile(&existing, &wanted), (vec!["bar-3".to_string()], vec!["bar-1".to_string()]));
}
```

Update the existing `widget_rect` tests to pass `PRIMARY` as the monitor; `taskbar_on_top_gives_none` keeps returning `None`.

- [ ] **Step 2: Run** Rust tests. Expected: FAIL (signature / missing functions).
- [ ] **Step 3: Implement** the Interfaces above.
- [ ] **Step 4: Run** Rust tests and `cargo check`. Expected: PASS.
- [ ] **Step 5: Live check** `npm run tauri dev`: one bar in each taskbar (owner's PC: primary and `-1920,1032,0,1080`), CPU numbers equal on both; a panel opened from the left bar opens above the left bar. Screenshot both taskbar areas into `.superpowers/live/`.
- [ ] **Step 6: Commit** `feat(ui): one bar per taskbar`.

### Task 6: Bar — new widgets, order, compact mode

**Files:**
- Modify: `index.html`, `src/render.ts`, `src/render.test.ts`, `src/main.ts`, `src/styles.css`

**Interfaces:**
- Consumes: Task 4 `BarSettings` (`settings` event, `snapshot.settings`), `SystemStats.gpuPercent`, `SystemStats.net`.
- Produces (`render.ts`):
  - `export type Widget = "orca" | "screen" | "system" | "gpu" | "network" | "media"`; `Show` gains `gpu`, `network`; `export interface BarSettings { show: Show; order: Widget[]; compact: boolean }`.
  - `export function formatRate(bps: number, compact: boolean): string` — non-compact: under 1 MB/s `"<n> KB/s"` (integer KB, `0 KB/s` idle); from 1 MB/s `"x,y MB/s"` with one decimal under 10 and integer from 10. Compact: MB/s always one decimal, no unit (`"0,0"`, `"2,4"`, `"12,0"`). 1 KB = 1024 B, 1 MB = 1024 KB.
  - `export function orcaTexts(ind: Indicator, compact: boolean): { waiting: string; working: string; done: string }` — non-compact as today; compact: the bare counts.
  - `export function applyOrder(root: HTMLElement, order: Widget[])` — re-appends widget elements in order (`system` = `#cpu-meter` then `#ram-meter`; `gpu` = `#gpu-meter`; `network` = `#net`), with one `.sep` between consecutive widgets (reuse existing seps, create more as needed); no-op when DOM order already matches.
  - `applySettings(root, settings)` = `applyShow` + `applyOrder` + `document.body.classList.toggle("compact", settings.compact)`.
  - `renderSystem` writes `#gpu` (`"34%"`) and `#net-down`/`#net-up`, and hides `#gpu-meter` / `#net` (`hidden`) when their value is `null`.
  - Every value element gets `title` with the full non-compact text (`"CPU 58%"`, `"RAM 21 GB"`, `"GPU 34%"`, `"↓ 2,4 MB/s ↑ 120 KB/s"`, `"288 online"`, the Orca full sentence).
  - `dropOrder` = the Global Constraints list.
- HTML: `#gpu-meter.meter.clickable` (`<span class="dim word">GPU</span>` + icon `<svg class="icon">` + `#gpu.num`), `#net.meter.clickable` (`↓` `#net-down.num` `↑` `#net-up.num`); CPU/RAM get the same `.word` + `.icon` pair; `#online-word` gets `.word`. CSS: `.icon { display: none }`, `body.compact .word { display: none }`, `body.compact .icon { display: inline }`, `body.compact #media-title { display: none }`; `#gpu-meter` min-width like `#cpu-meter`; `#net-down, #net-up` min-width `7.5ch` (compact `3.5ch`); compact Orca counts colored by state (waiting amber/red, working normal, done muted).
- `main.ts`: GPU and network meters open the System panel anchored at themselves; compact Orca text uses `orcaTexts`.

- [ ] **Step 1: Write failing tests** in `render.test.ts`:

```ts
describe("formatRate", () => {
  it("formats full", () => {
    expect(formatRate(0, false)).toBe("0 KB/s");
    expect(formatRate(120 * 1024, false)).toBe("120 KB/s");
    expect(formatRate(2.4 * 1024 * 1024, false)).toBe("2,4 MB/s");
    expect(formatRate(12.6 * 1024 * 1024, false)).toBe("13 MB/s");
  });
  it("formats compact", () => {
    expect(formatRate(0, true)).toBe("0,0");
    expect(formatRate(120 * 1024, true)).toBe("0,1");
    expect(formatRate(12 * 1024 * 1024, true)).toBe("12,0");
  });
});

describe("orcaTexts", () => {
  const ind = { waiting: 1, working: 7, done: 2, overdue: false };
  it("words when full", () => expect(orcaTexts(ind, false)).toEqual({ waiting: "1 esperando você", working: "7 rodando", done: "2 terminaram" }));
  it("counts when compact", () => expect(orcaTexts(ind, true)).toEqual({ waiting: "1", working: "7", done: "2" }));
});

describe("applyOrder", () => {
  it("reorders widgets with one separator between", () => {
    document.body.innerHTML = `<div id="w"><div id="orca"></div><span class="sep"></span><div id="screen"></div><span class="sep"></span><div id="cpu-meter"></div><div id="ram-meter"></div><span class="sep"></span><div id="gpu-meter"></div><span class="sep"></span><div id="net"></div><span class="sep"></span><div id="media"></div></div>`;
    const root = document.getElementById("w")!;
    applyOrder(root, ["media", "system", "orca", "screen", "gpu", "network"]);
    const ids = Array.from(root.children).map((el) => el.id || "|");
    expect(ids).toEqual(["media", "|", "cpu-meter", "ram-meter", "|", "orca", "|", "screen", "|", "gpu-meter", "|", "net"]);
  });
});
```

Add `environment: "jsdom"` only for this file if vitest is node-only (`// @vitest-environment jsdom` is a comment — instead set `test.environmentMatchGlobs` or `environment: "jsdom"` in `vite.config.ts`, add `jsdom` devDependency).

- [ ] **Step 2: Run** `npm test`. Expected: FAIL (missing exports).
- [ ] **Step 3: Implement** the Interfaces above.
- [ ] **Step 4: Run** `npm test` and `npm run build`. Expected: PASS, build OK.
- [ ] **Step 5: Live check** in dev: GPU and network show and stay still (12 screenshots, separator columns identical); compact toggled through `set_settings` from devtools or Task 7 shows `● 1 · 7`.
- [ ] **Step 6: Commit** `feat(ui): gpu and network meters, widget order and compact mode`.

### Task 7: Settings panel

**Files:**
- Modify: `panel.html`, `src/panel.ts`, `src/panel.css`, `src/render.ts`, `src/render.test.ts`, `src-tauri/src/panel.rs`, `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: Task 4 `get_settings`/`set_settings`, `config` event; Task 5 `toggle_panel(window, kind, anchor_x)`.
- Produces:
  - `PanelKind::Settings` (`"settings"`), TS `PanelKind` gains `"settings"`.
  - Menu (`show_menu`): items `Configurações…` (id `settings`) and `Sair`; `on_menu("settings")` opens the Settings panel anchored at the clicked bar at the last right-click x (`show_menu` receives `anchor_x` from `main.ts`, stored in `PanelRuntime` before popup). All v2 check items and their `MENU_*` constants are removed.
  - `render.ts`: `export function moveItem<T>(list: T[], from: number, to: number): T[]` (pure, returns new array); `export const widgetLabels: Record<Widget, string>` = Orca, Screen, CPU e RAM, GPU, Rede, Música.
  - `panel.html` `#settings-view` with sections **Barra**, **Monitores**, **Aparência**, **Avisos**, **Sistema** exactly as the spec words them: switches "Modo compacto", "Quando precisa de você", "Quando termina", "Com som", "Iniciar com o Windows"; radios "Todos os monitores" / "Só o principal"; line "Versão 0.3.0" from `getVersion()` (`@tauri-apps/api/app`); with `show.orca` off the three Avisos switches are `disabled` with the muted line "Ligue o Orca na barra pra receber avisos".
  - Widget rows: drag handle (`⋮⋮`), name, switch. Reorder with pointer events on the handle (`pointerdown` → track `pointermove` over rows → `pointerup` calls `moveItem` and `set_settings`). Every control change calls `set_settings` with the whole edited config; the panel re-renders from the returned config.
  - Switches are `<button role="switch" aria-checked>` styled in `panel.css`, 36×20, accent `#4c8dff` on.

- [ ] **Step 1: Write failing tests** in `render.test.ts`:

```ts
describe("moveItem", () => {
  it("moves down and up without mutating", () => {
    const list = ["a", "b", "c", "d"];
    expect(moveItem(list, 0, 2)).toEqual(["b", "c", "a", "d"]);
    expect(moveItem(list, 3, 0)).toEqual(["d", "a", "b", "c"]);
    expect(moveItem(list, 1, 1)).toEqual(list);
    expect(list).toEqual(["a", "b", "c", "d"]);
  });
});
```

and in `panel.rs` tests: `assert_eq!(serde_json::to_string(&PanelKind::Settings).unwrap(), "\"settings\"");`

- [ ] **Step 2: Run** `npm test` and Rust tests. Expected: FAIL.
- [ ] **Step 3: Implement** the Interfaces above.
- [ ] **Step 4: Run** `npm test`, `npm run build`, Rust tests. Expected: PASS.
- [ ] **Step 5: Live check** in dev: right-click → Configurações… opens above the clicked bar; switching GPU off hides it on both bars; dragging Música to the top moves it on both bars; "Só o principal" removes the second bar within a second; closing and reopening shows the saved state; `config.toml` holds the new keys.
- [ ] **Step 6: Commit** `feat(settings): settings panel`.

### Task 8: Version, docs, release build check

**Files:**
- Modify: `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` (version `0.3.0`), `README.md` (features: todos os monitores, Configurações, GPU, Rede; config keys table)

- [ ] **Step 1:** Bump versions, update README in PT-BR.
- [ ] **Step 2: Run** `npm test`, Rust tests, `npm run tauri build`. Expected: PASS, NSIS installer produced.
- [ ] **Step 3:** Install the built setup silently, run it, measure private memory of the process tree with both bars and panel closed; record the number in the ledger. Expected: under 2× the v2 figure (106.8 MB).
- [ ] **Step 4: Commit** `chore(release): 0.3.0`.
