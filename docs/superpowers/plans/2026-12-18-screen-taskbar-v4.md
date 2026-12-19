# Screen Taskbar v4 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship 0.4.0 with a microphone switch, changelog on the update pill, an accent color, and OBS status on the bar.

**Architecture:** Each feature is a Rust reader (Windows API or OBS websocket) polled on a background thread that emits a Tauri event, plus a pure render function in `src/render.ts` that the bar calls. Config grows two widgets and an `accent` key; the accent reaches the bar and the panel through the existing `settings` event as a CSS variable.

**Tech Stack:** Tauri 2, Rust 2024, windows 0.101, tungstenite (sync websocket), sha2, base64; vanilla TS + vitest/happy-dom.

**Spec:** `docs/superpowers/specs/2026-12-18-screen-taskbar-design.md`, section "v4".

## Global Constraints

- Source is comment-free. Player-facing text PT-BR.
- Commits: English Conventional Commits, no AI trailer.
- Rust test command: `cargo test --manifest-path src-tauri/Cargo.toml -j 2`; TS: `npx vitest run` and `npx tsc --noEmit`.
- Status colors keep meaning: waiting `#ffb02e`, done `#3ccf7a`, overdue/muted/REC `#ff5d5d`, update pill green.
- Version 0.4.0.

## Review Focus

- `config.toml` with an unknown `accent` value must not reset the whole config (lenient field).
- Old `config.toml` without `mic`/`obs` in `order` or `show` gets them appended and on.
- OBS closed mid-session: widget hides within ~2 s; reconnect after OBS restarts without restarting the taskbar.
- OBS with websocket off: no busy reconnect loop (back off to 5 s).
- No capture device: mic widget hidden, toggle is a no-op.

---

### Task 1: Config schema

**Files:** Modify `src-tauri/src/config.rs`, `src/render.ts` (types only), `src/panel.ts` (Config type).

**Interfaces — Produces:**
- `Widget::{Mic, Obs}` (serde `mic`, `obs`), `Widget::ALL` = Orca, Screen, System, Gpu, Network, Media, Mic, Obs.
- `Show { .., mic: bool, obs: bool }` default true.
- `pub enum Accent { #[default] Azul, Verde, Roxo, Rosa, Laranja, Vermelho, Ciano, Amarelo }` serde lowercase; `Config.accent: Accent` with `deserialize_with = "lenient_accent"` (unknown string → `Azul`).
- TS: `Widget` adds `"mic" | "obs"`, `Show` adds `mic`, `obs`; `type Accent`; `widgetLabels.mic = "Microfone"`, `widgetLabels.obs = "OBS"`.

- [ ] Tests in config.rs: `defaults_v4` (show.mic, show.obs true, accent Azul, order ends with Mic, Obs); `old_order_gets_new_widgets` (order `["media","orca"]` → normalized contains Mic, Obs at the end); `unknown_accent_falls_back` (`accent = "chartreuse"` plus `compact = true` → accent Azul and compact still true); `accent_round_trips` (Roxo).
- [ ] Run, watch fail, implement, run green. Commit `feat(config): mic and obs widgets and accent color`.

### Task 2: Accent color

**Files:** `src-tauri/src/lib.rs` (BarSettings), `src/render.ts`, `src/main.ts`, `src/panel.ts`, `src/styles.css`, `src/panel.css`, `src/render.test.ts`.

**Interfaces:**
- Consumes: `Accent` from Task 1.
- Produces: `BarSettings.accent` (camelCase JSON `accent`); TS `accents: Record<Accent, string>` = azul `#4ea1ff`, verde `#3ccf7a`, roxo `#a78bfa`, rosa `#f472b6`, laranja `#fb923c`, vermelho `#f87171`, ciano `#22d3ee`, amarelo `#facc15`; `accentNames: Record<Accent, string>` PT-BR capitalized; `applyAccent(doc: HTMLElement, accent: string)` sets `--accent` on the element, unknown → azul.

- [ ] Tests: `applyAccent sets the css variable` (roxo → `#a78bfa`); `applyAccent unknown falls back to azul`.
- [ ] Implement. `applySettings` calls `applyAccent(document.documentElement, settings.accent)`. CSS: bar `.icon`, `.arrow`, `#media .note`, `.dot.working`, mic icon use `var(--accent)`; panel `.switch[aria-checked=true]`, `.choice[aria-pressed=true]`, slider fill, `.check-update` use `var(--accent)` (keep `#4c8dff` fallback via `--accent` default on `:root`).
- [ ] Panel: Aparência gets "Cor de destaque" row of 8 round swatch buttons (`.swatch`, `aria-pressed`, `title` = name); click saves `accent`. Panel applies accent at start from `snapshot.settings.accent` and on every `config` event.
- [ ] Green, commit `feat(ui): accent color`.

### Task 3: Microphone

**Files:** Create `src-tauri/src/mic.rs`; modify `lib.rs`, `index.html`, `render.ts`, `main.ts`, `styles.css`, `render.test.ts`.

**Interfaces — Produces:**
- `mic::muted() -> Option<bool>` (default capture eConsole; None when no device), `mic::set_muted(muted: bool) -> bool` (every active capture endpoint; true if at least one succeeded).
- Command `toggle_mic() -> Option<bool>` (reads, sets `!muted`, returns new state). Event `mic: Option<bool>`, `Snapshot.mic`.
- TS `renderMic(el: HTMLElement, muted: boolean | null)`: hidden when null; class `muted` toggled; title `Microfone mutado. Clique pra desmutar.` / `Microfone ligado. Clique pra mutar.`
- `widgetElements.mic = ["mic"]`; dropOrder gains `#obs` after `#net` and `#mic` after `#gpu-meter`.

- [ ] Tests (TS): `renderMic hides without device`, `renderMic muted sets class and title`, `renderMic live title`. Rust: `live_mic` (ignored) reads `muted()` Some.
- [ ] Implement. Polling: in `start_media` loop every second when `show.mic`, emit on change.
- [ ] Green, commit `feat(mic): microphone mute switch on the bar`.

### Task 4: Update notes

**Files:** `lib.rs`, `main.ts`, `render.ts`, `render.test.ts`.

**Interfaces — Produces:** `#[derive(Serialize, Clone)] struct UpdateOffer { version: String, notes: Option<String> }`; `Snapshot.update: Option<UpdateOffer>`; `update` event payload `Option<UpdateOffer>`; TS `updateTooltip(version: string, notes: string | null): string`.

- [ ] Tests: `updateTooltip without notes` → `Versão 0.4.0 disponível. Clique pra atualizar agora.`; `updateTooltip with notes` (`"- Mic na barra\n- Cor de destaque"`) → `Versão 0.4.0 disponível\n\n• Mic na barra\n• Cor de destaque\n\nClique pra atualizar agora.`; blank/whitespace notes behave as none.
- [ ] Implement (`notes` from `Update.body`, trimmed, empty → None). Green, commit `feat(update): show the changelog on the update pill`.

### Task 5: OBS

**Files:** Create `src-tauri/src/obs.rs`; modify `Cargo.toml` (tungstenite, sha2; windows feature `Win32_System_Diagnostics_ToolHelp`), `lib.rs`, `index.html`, `render.ts`, `main.ts`, `styles.css`, `render.test.ts`.

**Interfaces — Produces:**
- `ObsSettings { port: u16, password: Option<String> }`, `obs::read_settings(json: &str) -> Option<ObsSettings>` (password only when `auth_required`), `obs::settings_path() -> PathBuf`.
- `obs::auth(password, salt, challenge) -> String` = base64(sha256(base64(sha256(password+salt)) + challenge)).
- `#[serde(rename_all="camelCase")] ObsStatus { connected: bool, recording: bool, record_ms: u64, streaming: bool, stream_ms: u64 }`; event `obs: Option<ObsStatus>` (None = OBS not running); `Snapshot.obs`.
- `obs::running() -> Option<u32>` (pid of obs64.exe/obs32.exe/obs.exe via ToolHelp), `obs::focus(pid) -> bool` (EnumWindows, first top-level window of pid with non-empty title; SW_RESTORE if iconic else SW_SHOW, SetForegroundWindow). Command `focus_obs()`.
- `ObsClient` (tungstenite over `TcpStream` with 1 s read timeout): `connect(settings) -> Result<Self>` does Hello/Identify(rpcVersion 1, eventSubscriptions 0); `status(&mut self) -> Result<ObsStatus>` sends `GetRecordStatus` and `GetStreamStatus` (op 6), reads op 7 by requestId, `outputActive`/`outputDuration`.
- Poller thread: every 1 s when `show.obs`; not running → None; running and no client → try connect at most every 5 s, failure → `ObsStatus { connected: false, .. }`; client error → drop client.
- TS `formatDuration(ms)` (`12:34`, `1:02:03`), `renderObs(el, status: ObsStatus | null)`: null → hidden; not connected → `● OBS` gray, websocket hint title; idle → `● OBS` gray, title `OBS aberto. Clique pra abrir.`; live/rec → class `live`, text `LIVE 1:02:03` and/or `● REC 12:34` (LIVE first). `widgetElements.obs = ["obs"]`.

- [ ] Tests (Rust): `auth_matches_reference` (password `supersecretpassword`, salt `lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=`, challenge `+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=`, expected value cross-checked with Python hashlib before writing); `reads_password_when_auth_required`; `no_password_without_auth`; `bad_json_is_none`. Live ignored `live_obs_running`.
- [ ] Tests (TS): `formatDuration`, `renderObs hidden when closed`, `renderObs websocket off hint`, `renderObs recording`, `renderObs live and rec`.
- [ ] Implement, green, commit `feat(obs): recording and live status on the bar`.

### Task 6: Release prep

**Files:** `CHANGELOG.md`, `README.md`, `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`.

- [ ] CHANGELOG `## 0.4.0` PT-BR items for the four features; README features/config keys (`accent`, `show.mic`, `show.obs`); bump 0.4.0 everywhere (`Cargo.lock` via cargo check).
- [ ] Full suites + `npm run build` green. Commit `chore(release): 0.4.0`.
