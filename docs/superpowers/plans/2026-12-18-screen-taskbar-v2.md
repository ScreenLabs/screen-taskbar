# Screen Taskbar v2 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the Orca dots with a worded indicator and a click-open panel (with replies), and add toasts, a media player, a top-processes panel, a right-click settings menu and auto-update.

**Architecture:** The Rust side keeps doing all Windows and CLI work and emits events. A second Tauri window `panel` (its own `panel.html` + `src/panel.ts`) shows the Orca and system flyouts. Pure logic lives in small functions with unit tests: Rust ones under `#[cfg(test)]`, TypeScript ones under vitest. Win32/WinRT glue is verified live.

**Tech Stack:** Tauri 2, Rust 2024, windows 0.101, sysinfo 0.40, vanilla TS + Vite 8, vitest, tauri-plugin-notification, tauri-plugin-updater, GitHub Actions `tauri-apps/tauri-action`.

**Spec:** `docs/superpowers/specs/2026-12-18-screen-taskbar-design.md`. Section "v2" wins over the v1 sections.

## Global Constraints

- Source is comment-free (no `//`, no `/* */`, no doc comments) in Rust, TS, CSS and HTML.
- Commits are English Conventional Commits with no `Co-Authored-By` or any AI trailer.
- All text a person sees is PT-BR, exact strings as the spec gives them.
- Total RAM stays within 50 to 100 MB. No `backdrop-filter`/blur, no constant repaints, update only changed DOM nodes.
- Nothing secret is committed. The updater private key and its password live only in GitHub secrets and in a backup outside the repo.
- Waiting turns red at 10 minutes or more (`#ff5d5d`). Toast body is cut to 120 chars. Panel is 380 px wide, max 60% of work area tall. Media title max 180 px. Process lists show the top 5.
- Bar drop order: `· N terminaram`, media title, word "online", `· N rodando`, whole media group, RAM, CPU. The waiting part never drops.

## Review Focus

1. Clicking the Orca indicator while the panel is open closes it. It must not close on blur and then reopen on the same click. Test: `shouldOpenAfterBlur` in Task 4.
2. A reply with quotes, newlines or `&|<>^` reaches the chat verbatim. Pass it as one argv element, never through a shell. Test: `send_args_keep_text_verbatim` in Task 2.
3. A title or message with emoji or accented letters is cut on a char boundary without panicking. Tests: `notice_body_cut_on_char_boundary` (Task 1) and `truncate` stays char-safe (Task 3).
4. The first Orca poll after start, or the first poll after Orca was hidden and shown again, never fires toasts. Test: `transitions_none_without_previous` in Task 1. Task 5 resets the previous list to `None` when Orca is hidden.
5. Right-click menu and panel must close when the person clicks elsewhere, even though the bar is a non-activating window. Verify live in Tasks 4 and 8.

---

### Task 1: Orca data v2 (details, reply flag, transitions)

**Files:**
- Modify: `src-tauri/src/orca.rs`

**Interfaces:**
- Produces:
  - `pub enum AgentKind { Chat, Terminal }` (serde lowercase).
  - `Agent` gains `kind: AgentKind`, `blocked: bool` (raw state was `blocked`), `repo: String`, `workspace: String`, `last_message: String`.
  - `Chip` (camelCase serde) gains `kind: AgentKind`, `repo: String`, `workspace: String`, `lastMessage: String`, `canReply: bool` (= kind Chat, state Waiting, not blocked).
  - `pub enum NoticeKind { Waiting, Done }`.
  - `pub struct Notice { pub kind: NoticeKind, pub title: String, pub body: String }`.
  - `pub fn transitions(previous: Option<&[Agent]>, next: &[Agent]) -> Vec<Notice>`.
  - `pub fn notice_body(message: &str) -> String`, which cuts to 120 chars plus `…` when longer.
- Rules for `transitions`:
  - `None` means no notices.
  - An agent whose state became Waiting (it was absent, or had a different state) produces Waiting with title `"<title> precisa de você"` and body `notice_body(last_message)`.
  - An agent present before with a state other than Done that is now Done produces Done with title `"<title> terminou"` and an empty body.
  - An empty title becomes "Sem título" in both.

- [ ] **Step 1: Write failing tests** in the existing `#[cfg(test)] mod tests`:
  - `parse_reads_details`: an agent JSON with `kind:"chat"`, `repo:"r"`, `workspace:"w"`, `lastAssistantMessage:"m"` gives those values. Missing fields give `""`, and kind defaults to Chat.
  - `can_reply_only_for_waiting_chat`: chat+waiting gives `true`; chat+blocked gives `false`; terminal+waiting gives `false`.
  - `transitions_none_without_previous`: `transitions(None, &[waiting])` is empty.
  - `transitions_working_to_waiting`: gives one Waiting notice with title `"Loja precisa de você"`.
  - `transitions_new_agent_waiting`: an agent absent before and now waiting gives a Waiting notice.
  - `transitions_waiting_stays_quiet`: waiting to waiting gives nothing.
  - `transitions_working_to_done`: gives a Done notice titled `"Loja terminou"`. An agent that is new and already done gives nothing.
  - `notice_body_cut_on_char_boundary`: a 130-char string of `"é"` gives 120 `é` plus `…`. Short text is unchanged.
- [ ] **Step 2:** Run `cargo test --lib orca` in `src-tauri`. Expected: compile errors or failures on the new tests.
- [ ] **Step 3:** Implement the interfaces above. `map_state` keeps blocked mapping to Waiting, and the parser also records `blocked`.
- [ ] **Step 4:** Run `cargo test --lib`. Expected: all pass (v1's 29 tests + new).
- [ ] **Step 5:** Commit `feat(orca): parse chat details and detect state transitions`.

### Task 2: Reply command

**Files:**
- Modify: `src-tauri/src/orca.rs`, `src-tauri/src/lib.rs`

**Interfaces:**
- Produces:
  - `pub fn send_args(id: &str, text: &str) -> Vec<String>`, which returns `["agent","send",id,text,"--json"]`.
  - `pub fn parse_send_result(json: &str) -> Result<(), String>`. `ok:true` gives Ok. `ok:false` gives `Err(error.message)`. Unparseable JSON gives `Err("Resposta inválida do Orca")`.
  - `pub async fn send_reply(cli: &str, id: &str, text: &str) -> Result<(), String>`. It uses the same temp-file stdout trick and CREATE_NO_WINDOW as `fetch_agents_json`, with a 30 s timeout. The file name is `screen-taskbar-send-<pid>.json`, and the file is deleted after reading.
  - Tauri command `reply(id: String, text: String) -> Result<(), String>`. It rejects text that is empty after trim with `Err("Escreva uma resposta")`.

- [ ] **Step 1: Failing tests:**
  - `send_args_keep_text_verbatim`: the text `"a \"b\" & c\n<d>|^"` comes through as one element, unchanged.
  - `parse_send_ok`: `{"ok":true,"result":{}}` gives Ok.
  - `parse_send_error`: the real error shape (`{"ok":false,"error":{"code":"agent_unknown","message":"No agent x"}}`) gives `Err("No agent x")`.
  - `parse_send_garbage`: gives Err with the PT-BR message.
- [ ] **Step 2:** Run `cargo test --lib orca`. Expected: FAIL.
- [ ] **Step 3:** Implement the functions and register `reply` in `invoke_handler`. Pass the args with `Command::args`, with no shell.
- [ ] **Step 4:** Run `cargo test --lib`. Expected: PASS.
- [ ] **Step 5:** Commit `feat(orca): send replies to waiting chats`.

### Task 3: Vitest and indicator text

**Files:**
- Modify: `package.json` (devDependency `vitest`, script `"test": "vitest run"`), `src/render.ts`, `index.html`, `src/styles.css`
- Test: `src/render.test.ts`

**Interfaces:**
- Consumes: `Chip` from Task 1 (`kind`, `repo`, `workspace`, `lastMessage`, `canReply`). Update the TS `Chip` type to match.
- Produces in `src/render.ts`:
  - `export const OVERDUE_MS = 600_000`.
  - `export interface Indicator { waiting: number; working: number; done: number; overdue: boolean }`.
  - `export function indicator(chips: Chip[], nowMs: number): Indicator`. `overdue` is true when some waiting chip has `nowMs - updatedAtMs >= OVERDUE_MS`.
  - `export function ago(nowMs: number, atMs: number): string` returns `"agora"` (under 60 s), `"N min"` (under 60 min) or `"N h"`.
  - `export function renderOrca(root: HTMLElement, chips: Chip[], nowMs: number)`. The markup is one `#orca-pill` with `#orca-waiting` (dot + `"N esperando você"`), `#orca-working` (`"· N rodando"`) and `#orca-done` (`"· N terminaram"`). A zero part is hidden. With waiting 0, the first visible part drops its leading `"· "`. `#orca-waiting.overdue` is set when overdue.
  - `dropOrder = ["#orca-done", "#media-title", "#online-word", "#orca-working", "#media", "#ram-meter", "#cpu-meter"]`. Delete the old pill/dot code and `orcaSummary`.
- CSS: `.overdue` is `#ff5d5d` and its dot stops blinking, staying solid red.

- [ ] **Step 1:** Run `npm i -D vitest`, add the script, then write `src/render.test.ts`:
  - `indicator counts states`: 2 waiting, 3 working, 1 done.
  - `indicator overdue at ten minutes`: a waiting chip updated exactly 600 000 ms ago gives `overdue` true, and 599 999 ms gives false.
  - `ago labels`: `ago(0+59_000,0)="agora"`, `ago(120_000,0)="2 min"`, `ago(7_200_000,0)="2 h"`.
  - `truncate keeps emoji whole`: `truncate("😀".repeat(30), 18)` has 18 code points and ends with `…`.
- [ ] **Step 2:** Run `npm test`. Expected: FAIL (`indicator`/`ago` missing).
- [ ] **Step 3:** Implement, and replace the Orca markup in `index.html`.
- [ ] **Step 4:** Run `npm test` and `npm run build`. Expected: PASS, build ok.
- [ ] **Step 5:** Commit `feat(ui): worded orca indicator with overdue state`.

### Task 4: Panel window and Orca panel

**Files:**
- Create: `panel.html`, `src/panel.ts`, `src/panel.css`, `src-tauri/src/panel.rs`
- Modify: `vite.config.ts` (rollup input `index.html` + `panel.html`), `src-tauri/tauri.conf.json` (window `panel`: 380 x 400, decorations false, transparent, alwaysOnTop, skipTaskbar, resizable false, shadow false, visible false, focus true, url `panel.html`, same `additionalBrowserArgs`), `src-tauri/capabilities/default.json` (windows `["bar","panel"]`), `src-tauri/src/lib.rs`, `src/main.ts`, `src/render.ts`
- Test: `src/render.test.ts`, `panel.rs` unit tests

**Interfaces:**
- Consumes: `reply` (Task 2), `Chip` (Task 1), `ago` (Task 3).
- Produces:
  - `pub enum PanelKind { Orca, System }`, with serde lowercase.
  - `pub fn panel_rect(bar: Rect, anchor_x: i32, width: i32, height: i32, work_top: i32, work_right: i32, gap: i32) -> Rect`.
    - `left` = `bar.left + anchor_x`, clamped so `left + width <= work_right`.
    - `bottom` = `bar.top - gap`.
    - `height` is capped at `(bar.top - work_top) * 60 / 100`.
    - Use gap 8 px scaled.
  - Tauri commands:
    - `toggle_panel(kind: PanelKind, anchor_x: f64)`. `anchor_x` is CSS px within the bar, and Rust scales it. The command emits `panel-kind` to the panel window, positions it, shows it and focuses it. If the panel is already visible with the same kind, it hides it.
    - `panel_height(height: f64)`. The panel reports its content height, and Rust re-applies `panel_rect`.
    - `hide_panel()`.
    - `open_orca()`: v1's version minus the mark-seen part.
    - `mark_done_seen()`: the mark-seen code moved out of v1's `open_orca`, called when the Orca panel opens.
  - TS in `render.ts`:
    - `export function panelSections(chips: Chip[]): { title: string; chips: Chip[] }[]`. Titles are `"Esperando você"`, `"Rodando"` and `"Terminou"`. Empty sections are skipped, and each section is sorted by `updatedAtMs` desc.
    - `export function shouldOpenAfterBlur(lastHideMs: number, nowMs: number): boolean`. It returns false when the gap is under 300 ms. The bar uses it so a click on the indicator right after blur-close does not reopen.
- Panel behaviour, as in the spec "Orca panel":
  - Rows show dot, title, time and `repo · workspace`.
  - The message is clamped to 2 lines with `-webkit-line-clamp`.
  - Waiting rows show "esperando há N min", in red when overdue.
  - When `canReply`, the row has an `<input placeholder="Responder…">`.
  - Enter disables the input and invokes `reply`.
    - On Ok, the input shows "Enviado" and clears.
    - On Err, a red line shows the error and the text is kept.
  - Terminal or blocked waiting rows show "Responda no Orca".
  - Clicking a row outside the input invokes `open_orca` and `hide_panel`.
  - Esc and window blur (`getCurrentWindow().onFocusChanged`) call `hide_panel`.
  - The panel listens to `orca` events to stay live, and re-renders the time labels every 30 s.

- [ ] **Step 1: Failing tests:**
  - Rust `panel_rect_sits_above_bar`. With bar `{left:12, top:1032, right:700, bottom:1080}`, anchor 0, width 380, height 300, work_top 0, work_right 1920 and gap 8, the result is `{left:12, top:724, right:392, bottom:1024}`.
  - Rust `panel_rect_caps_height`: with height 2000, the height is 619.
  - Rust `panel_rect_clamps_right`: with anchor 1700, the right edge is 1920.
  - TS `panelSections orders and skips empty`.
  - TS `shouldOpenAfterBlur`: `(1000,1200)` is false and `(1000,1400)` is true.
- [ ] **Step 2:** Run `cargo test --lib panel` and `npm test`. Expected: FAIL.
- [ ] **Step 3:** Implement. The bar's indicator click invokes `toggle_panel("orca", el.getBoundingClientRect().left)`.
- [ ] **Step 4:** Run `cargo test --lib`, `npm test` and `npm run build`. Expected: PASS.
- [ ] **Step 5: Live check.** Run `npm run tauri dev`, click the indicator and take a screenshot.
  - The panel sits above the taskbar with rows filled from real chats.
  - Clicking the desktop closes it.
  - A second click on the indicator closes it and does not reopen it.
  - Esc closes it.
- [ ] **Step 6:** Commit `feat(ui): orca panel with replies`.

### Task 5: Toasts

**Files:**
- Modify: `src-tauri/Cargo.toml` (`tauri-plugin-notification`), `src-tauri/src/lib.rs`, `src-tauri/capabilities/default.json` (`notification:default`)

**Interfaces:**
- Consumes: `transitions` and `Notice` (Task 1). Consumes `Config.notifications` and `Config.show.orca` from Task 8. Until Task 8 lands, treat both as `true`, and wire them in Task 8.
- The Orca poller keeps `previous: Option<Vec<Agent>>`. After each successful fetch it sends each notice through `app.notification().builder().title(..).body(..).show()`, then sets `previous = Some(agents)`. A failed fetch leaves `previous` untouched. When Orca is hidden, `previous` is reset to `None`.

- [ ] **Step 1:** Implement. There is no new pure logic, so the tests are Task 1's.
- [ ] **Step 2:** Run `cargo test --lib`. Expected: PASS.
- [ ] **Step 3: Live check.** Run dev, have some chat move into waiting (ask the owner or use this session's own chat), and see the toast. Restarting the app gives no toast flood.
- [ ] **Step 4:** Commit `feat(orca): windows toasts on waiting and done`.

### Task 6: Top processes panel

**Files:**
- Modify: `src-tauri/src/system.rs`, `src-tauri/src/lib.rs`, `src/panel.ts`, `src/main.ts`

**Interfaces:**
- Produces:
  - `#[serde(rename_all="camelCase")] pub struct ProcRow { pub name: String, pub count: u32, pub cpu_percent: f32, pub memory_mb: u64 }`
  - `pub struct TopProcesses { pub cpu: Vec<ProcRow>, pub memory: Vec<ProcRow> }`
  - `pub fn top_processes(samples: &[(String, f32, u64)], limit: usize) -> TopProcesses`. Each sample is (exe name, cpu % already divided by core count, bytes).
    - Group by lowercase exe name, and display it without `.exe` with the first letter uppercased.
    - Sum cpu and memory, and count the processes.
    - Sort desc and keep the top `limit`.
  - `SystemSampler::processes(&mut self) -> Vec<(String, f32, u64)>`. It refreshes processes and divides cpu by the number of logical CPUs.
  - The sampler runs every 2 s only while `PanelKind::System` is open, gated by an `AtomicBool` in `State`, and emits `processes` with `TopProcesses`.
  - Clicking `#cpu-meter` or `#ram-meter` toggles `PanelKind::System`.
  - The panel shows two lists, "CPU" and "Memória". A row reads `Chrome (23)` with `12%` or `1,8 GB` (pt-BR number format: GB with one decimal from 1024 MB up, otherwise `N MB`).

- [ ] **Step 1: Failing tests:**
  - `top_groups_by_exe`: three `chrome.exe` and one `Code.exe` give a Chrome row with count 3 and summed cpu/memory, displayed as `Chrome`.
  - `top_sorts_and_limits`: 7 distinct samples with limit 5 give 5 rows sorted desc, independently for cpu and memory.
- [ ] **Step 2:** Run `cargo test --lib system`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test --lib`, `npm test` and `npm run build`. Expected: PASS.
- [ ] **Step 5: Live check.** Click RAM: the panel lists real processes and refreshes. Closing the panel stops the samples (no `processes` events in the console).
- [ ] **Step 6:** Commit `feat(system): top processes panel`.

### Task 7: Media player

**Files:**
- Create: `src-tauri/src/media.rs`
- Modify: `src-tauri/Cargo.toml` (windows features `Media_Control`, `Foundation`), `src-tauri/src/lib.rs`, `index.html`, `src/render.ts`, `src/main.ts`, `src/styles.css`

**Interfaces:**
- Produces:
  - `#[serde(rename_all="camelCase")] pub struct MediaInfo { pub title: String, pub artist: String, pub playing: bool }`
  - `pub fn media_label(title: &str, artist: &str) -> String`. It returns `"Título — Artista"`, or just the title when the artist is empty after trim.
  - `pub fn current() -> Option<MediaInfo>`. It uses `GlobalSystemMediaTransportControlsSessionManager::RequestAsync`, then the current session's media properties and playback info.
  - `pub fn control(action: MediaAction) -> bool`, where `MediaAction { Previous, Toggle, Next }` (serde lowercase) maps to `TrySkipPreviousAsync`, `TryTogglePlayPauseAsync` and `TrySkipNextAsync`.
  - A 1 s poller emits `media` with `Option<MediaInfo>` only when the value changed. It runs on a std thread, because WinRT calls are blocking.
  - Tauri command `media(action: MediaAction)`.
  - Bar markup: `#media` holds an inline SVG note, `#media-title` (max-width 180 px, ellipsis) and three SVG icon buttons. `#media` is hidden on `null`. The play button shows the pause icon while playing.

- [ ] **Step 1: Failing tests:** `media_label_joins` and `media_label_title_only`. Also add an `#[ignore]` test `live_current_media` that prints `current()`.
- [ ] **Step 2:** Run `cargo test --lib media`. Expected: FAIL.
- [ ] **Step 3:** Implement. In windows 0.101, block on async ops with `.join()`, or `.get()` if that is what the crate exposes. Check the crate source; do not guess.
- [ ] **Step 4:** Run `cargo test --lib`, `cargo test --lib media -- --ignored --nocapture` with Spotify or YouTube playing, `npm test` and `npm run build`. Expected: PASS, and the ignored test prints the playing song.
- [ ] **Step 5: Live check.** The title shows in the bar. Prev, play/pause and next work. Stopping media hides the group.
- [ ] **Step 6:** Commit `feat(media): now playing with transport buttons`.

### Task 8: Settings menu

**Files:**
- Modify: `src-tauri/src/config.rs`, `src-tauri/src/lib.rs`, `src/main.ts`, `src/render.ts`

**Interfaces:**
- Produces:
  - `#[serde(default)] pub struct Show { pub orca: bool, pub screen: bool, pub system: bool, pub media: bool }`. All fields default to `true`.
  - `Config` gains `show: Show`, `notifications: bool` (default `true`) and `autostart: bool` (default `true`).
  - `pub fn save(path: &Path, config: &Config) -> anyhow::Result<()>`.
  - Config is managed as `Mutex<Config>`. Pollers read the flags each loop: a hidden group skips its work and sleeps. The bar gets a `settings` event with `Show` and sets `hidden` on `#orca`, `#screen`, `#cpu-meter`/`#ram-meter` and `#media`, plus their separators.
  - Right-click on the bar: `contextmenu` calls preventDefault and invokes `show_menu`. Rust builds a `tauri::menu::Menu` with `CheckMenuItem`s "Orca", "Screen", "CPU e RAM", "Música", "Notificações" and "Iniciar com o Windows", a separator, and "Sair". It shows the menu with `window.popup_menu`.
  - A menu event flips the flag, calls `save` and re-emits `settings`. Autostart calls `enable()`/`disable()`. "Sair" calls `app.exit(0)`.
  - On start, when `autostart` is true, always call `enable()`, which rewrites the path to the current exe. Do this in release builds only, as v1 does.

- [ ] **Step 1: Failing tests** in `config.rs`:
  - `defaults_show_everything`.
  - `partial_show_keeps_others`: `"[show]\nmedia = false"` gives media false and the rest true.
  - `save_round_trips`: use tempfile; save then load gives an equal config.
- [ ] **Step 2:** Run `cargo test --lib config`. Expected: FAIL.
- [ ] **Step 3:** Implement. Wire Task 5's `notifications`/`show.orca` checks.
- [ ] **Step 4:** Run `cargo test --lib`, `npm test` and `npm run build`. Expected: PASS.
- [ ] **Step 5: Live check.**
  - Right-click opens our menu, not WebView2's.
  - Unchecking Música hides it at once, and the setting survives a restart.
  - Clicking elsewhere closes the menu.
  - With Orca unchecked, no `orca` CLI process runs (check Task Manager or `tasklist`).
- [ ] **Step 6:** Commit `feat(settings): right-click menu to toggle widgets`.

### Task 9: Auto-update and release workflow

**Files:**
- Create: `.github/workflows/release.yml`
- Modify:
  - `src-tauri/Cargo.toml`: add `tauri-plugin-updater`, `tauri-plugin-process`.
  - `src-tauri/tauri.conf.json`:
    - `bundle.createUpdaterArtifacts: true`.
    - `plugins.updater.pubkey` is the public key.
    - `endpoints: ["https://github.com/ScreenLabs/screen-taskbar/releases/latest/download/latest.json"]`.
    - `windows.installMode: "passive"`.
    - version `0.2.0`.
  - `package.json`: version `0.2.0`.
  - `src-tauri/Cargo.toml`: version `0.2.0`.
  - `src-tauri/src/lib.rs`, `src-tauri/capabilities/default.json`.
  - `README.md`: PT-BR. Covers update behaviour, that 0.1.0 needs one manual reinstall, and how to cut a release.

**Interfaces:**
- An updater task checks at start and every 6 h. When an update exists it runs `download_and_install`, then `app.restart()`. All errors are silent.
- The workflow triggers on `push: tags: ['v*']` and runs on `windows-latest`:
  - Install Node and Rust, run `npm ci`.
  - Run `tauri-apps/tauri-action@v0` with `tagName: ${{ github.ref_name }}`, `releaseName: Screen Taskbar ${{ github.ref_name }}` and `includeUpdaterJson: true`.
  - Pass env `GITHUB_TOKEN`, `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` from secrets.

- [ ] **Step 1:** Generate the key pair. Run `npx tauri signer generate -w "%USERPROFILE%\.tauri\screen-taskbar.key"` with a random password, and save the password next to it in `screen-taskbar.key.password`. Both files stay outside the repo. Put the `.pub` content in `tauri.conf.json`.
- [ ] **Step 2: STOP.** Ask the owner before `gh secret set TAURI_SIGNING_PRIVATE_KEY` and `gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD -R ScreenLabs/screen-taskbar`. This is an outward-facing change.
- [ ] **Step 3:** Implement the updater task, the workflow and the version bump.
- [ ] **Step 4:** Run `cargo test --lib`, `npm test`, `npm run build`, then `npm run tauri build` with the signing env vars set locally. Expected:
  - The NSIS installer is built.
  - `.sig` files are next to it.
  - `git status` shows no key file.
- [ ] **Step 5:** Run `git grep -n -I -E "PRIVATE|untrusted comment: rsign encrypted"`. Expected: no hit, since only the public key is in the repo.
- [ ] **Step 6:** Commit `feat(release): auto-update from github releases`. Tagging `v0.2.0` happens only after merge and with the owner's OK.

### Task 10: Panel created on demand

**Files:** `src-tauri/tauri.conf.json` (panel window `"create": false`), `src-tauri/src/lib.rs`, `src/panel.ts`.

- `toggle_panel` becomes `async`. When the `panel` window does not exist it builds it with `WebviewWindowBuilder::from_config` from the `panel` entry of the app config.
- New command `panel_kind() -> Option<PanelKind>`. The panel calls it on load, because a `panel-kind` event sent before the page loads is lost.
- `hide_panel_window` destroys the window instead of hiding it.
- Verify: the private memory of the app's process tree drops with the panel closed compared with before. Opening and closing still work.
- Commit `perf(ui): create the panel only while it is open`.

### Task 11: Music panel

**Files:** `src-tauri/src/media.rs`, `src-tauri/src/panel.rs` (`PanelKind::Media`), `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml` (windows `Storage_Streams`), `src/panel.ts`, `src/panel.css`, `src/render.ts`, `src/main.ts`, `index.html`.

**Pure functions, each with a test:**
- `media::app_name(aumid: &str) -> String`: takes the part after the last `!`, strips `.exe` and uppercases the first letter. `"SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"` gives `"Spotify"`, `"chrome.exe"` gives `"Chrome"`.
- `media::datetime_to_unix_ms(ticks: i64) -> i64`: computes `(ticks - 116_444_736_000_000_000) / 10_000`.
- `media::progress_ms(position_ms: u64, end_ms: u64, updated_ms: i64, now_ms: i64, playing: bool) -> u64`.
  - Paused: returns `position_ms`.
  - Playing: returns `position_ms` plus the time since `updated_ms`, capped at `end_ms` when `end_ms > 0`.
- TS `formatClock(ms)`: `185000` gives `"3:05"`, `3_725_000` gives `"1:02:05"`.

**Runtime:**
- `media::details() -> Option<MediaDetails { title, artist, album, app, playing, positionMs, durationMs, art: Option<String> }>`.
- `art` is a `data:image/...;base64,` URL read from `Thumbnail()`. It is cached by title + artist, so it is read once per track.
- While the Media panel is open, the 1 s media thread also emits `media-details` to the panel.

**Bar and panel:**
- Clicking `.note` or `#media-title` toggles `media`. Buttons keep their own action and stop propagation.
- The panel buttons call `media_control`.

**Verify:** run `cargo test --lib`, `npm test` and `npm run build`. Check `live_media_details` (ignored) with music playing.

**Commit:** `feat(media): music panel with art and progress`.
