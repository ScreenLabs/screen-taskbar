# Languages Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The app speaks Português and English, chosen in Settings, following the Windows display language by default.

**Architecture:** The native side owns the decision: it stores `language` (`auto`/`pt`/`en`), reads the Windows display language, resolves `auto` and publishes the resolved language inside the bar settings every window already receives. Every screen text lives in one typed table per language in `src/i18n.ts`. The native side words only what it shows itself (notice titles, the right-click menu); reply errors cross as codes and the frontend words them.

**Tech Stack:** Tauri 2, Rust (edition 2024, `windows` crate), TypeScript, Vitest with happy-dom.

**Spec:** `docs/superpowers/specs/2026-12-19-languages-design.md`

## Global Constraints

- Languages: `pt` and `en`. Number locales: `pt-BR` and `en-US`.
- Setting values: `auto` (default, also for existing installs), `pt`, `en`. Unknown or non-string value counts as `auto` and must not reset other settings.
- `auto`: Windows display language Portuguese gives `pt`; anything else gives `en`.
- Portuguese texts are the existing strings, byte for byte. No existing Portuguese test expectation changes its wording.
- Never translated: Orca, T3, T3 Code, Screen, OBS, REC, LIVE, CPU, RAM, GPU, online, KB/s, MB/s, MB, GB, min, h, and the selector names "Português" and "English".
- Config identifiers stay as they are (`accent = "azul"`).
- No new dependency, in npm or in Cargo. One new `windows` feature: `Win32_Globalization`.
- A language change applies without a restart.
- Version, CHANGELOG and installer are not touched.

## Review Focus

1. `language = "es"` or `language = 3` in `config.toml`: the app starts in `auto` and keeps the accent, order and the rest. Test in Task 3.
2. Language changed while the mic, OBS or update pill already show a state: their tooltips change at once, without waiting for the next native event. Test in Task 2 (render twice), wiring in Task 4.
3. A chat with an empty title: the row says "Untitled" and the notice says "Untitled needs you", never an empty title or the Portuguese words in English. Tests in Tasks 2 and 3.
4. A reply error code the frontend does not know (native side newer than the table), or a plain string: the row shows "Couldn't send", never `undefined` or the raw code. Test in Task 1.
5. A language value the frontend does not know (`undefined`, `"es"`): it falls back to English and does not throw. Test in Task 1.

---

## File structure

- Create `src/i18n.ts`: the two text tables, the current language, static-HTML filling, number formats, reply-error wording.
- Create `src/i18n.test.ts`.
- Modify `src/render.ts`: every text and number format read from the table; `BarSettings.lang`.
- Modify `src/main.ts`, `index.html`: bar window applies the language and re-renders on change.
- Modify `src/panel.ts`, `panel.html`: panel texts, the selector, error codes.
- Create `src-tauri/src/i18n.rs`: `Lang`, Windows display language, `resolve`, notice titles, menu labels.
- Modify `src-tauri/src/config.rs` (`Language`, `Config.language`), `agents.rs` (unworded notices, `ReplyError`), `orca.rs`, `t3.rs`, `lib.rs`, `Cargo.toml`.
- Modify `README.md`.

## Text table

Keys of `Texts` in `src/i18n.ts`. Portuguese is the existing string; English as below. Function keys take the value shown in braces.

| Key | Português | English |
|---|---|---|
| `locale` | `pt-BR` | `en-US` |
| `now` | agora | now |
| `waitingFor(label)` | esperando há {label} | waiting {label} |
| `failedNow` | falhou agora | failed just now |
| `failedAgo(label)` | falhou há {label} | failed {label} ago |
| `sectionWaiting` / `sectionWorking` / `sectionDone` | Esperando você / Rodando / Terminou | Waiting for you / Running / Finished |
| `countWaiting(n)` | {n} esperando você | {n} waiting for you |
| `countWorking(n)` | {n} rodando | {n} running |
| `countDone(n)` | 1 terminou; {n} terminaram | {n} finished |
| `untitled` | Sem título | Untitled |
| `widgets.orca` / `.system` / `.network` / `.media` / `.mic` | Chats (Orca e T3) / CPU e RAM / Rede / Música / Microfone | Chats (Orca and T3) / CPU and RAM / Network / Music / Microphone |
| `widgets.screen` / `.gpu` / `.obs` | Screen / GPU / OBS | same |
| `chips.*` | Chats, Screen, CPU e RAM, GPU, Rede, Música, Mic, OBS | Chats, Screen, CPU and RAM, GPU, Network, Music, Mic, OBS |
| `accents.*` | Padrão, Azul, Verde, Roxo, Rosa, Laranja, Vermelho, Ciano, Amarelo | Default, Blue, Green, Purple, Pink, Orange, Red, Cyan, Yellow |
| `update` | ↑ Atualizar | ↑ Update |
| `updating` | Atualizando… | Updating… |
| `installingVersion(v)` | Instalando a versão {v} | Installing version {v} |
| `versionAvailable(v)` | Versão {v} disponível | Version {v} is available |
| `clickToUpdate` | Clique pra atualizar agora. | Click to update now. |
| `andMore(n)` | …e mais {n} | …and {n} more |
| `obsIssues.serverOff` | existing | Turn on the WebSocket server in OBS (Tools › WebSocket Server Settings) to see REC and LIVE here. |
| `obsIssues.wrongPassword` | existing | OBS rejected the WebSocket password. Check it in Tools › WebSocket Server Settings and click Apply. |
| `obsIssues.unreachable` | Conectando ao OBS… | Connecting to OBS… |
| `obsLive` | Clique pra abrir o OBS. | Click to open OBS. |
| `obsOpen` | OBS aberto. Clique pra abrir. | OBS is open. Click to bring it up. |
| `micMuted` | Microfone mutado. Clique pra desmutar. | Microphone muted. Click to unmute. |
| `micOn` | Microfone ligado. Clique pra mutar. | Microphone on. Click to mute. |
| `previous` / `playPause` / `next` | Anterior / Tocar ou pausar / Próxima | Previous / Play or pause / Next |
| `nothingPlaying` | Nada tocando | Nothing playing |
| `windowsVolume` | Volume do Windows | Windows volume |
| `windowsVolumeHint` | existing `title` | Windows master volume, the same as the sound icon on the taskbar. |
| `replyIn(source)` | Responda no {source} | Reply in {source} |
| `replyPlaceholder` | Responder… | Reply… |
| `sent` | Enviado | Sent |
| `sendFailed` | Não consegui enviar | Couldn't send |
| `noChats` | Nenhum chat ativo | No active chats |
| `measuring` | Medindo… | Measuring… |
| `memory` | Memória | Memory |
| `widgetHint(label, on)` | {label}: ligado. Clique pra desligar, arraste pra mudar a ordem. (off: desligado / ligar) | {label}: on. Click to turn it off, drag to reorder. (off: off / turn it on) |
| `barParts` | Partes da barra | Bar parts |
| `monitors` / `monitorsAll` / `monitorsPrimary` | Monitores / Todos / Só o principal | Monitors / All / Primary only |
| `accentColor` / `custom` / `customColor` / `pickColor` | Cor de destaque / Personalizada / Cor personalizada / Escolher a cor | Accent color / Custom / Custom color / Pick the color |
| `checking` | Procurando… | Checking… |
| `updatingTo(v)` | Atualizando pra versão {v}… | Updating to version {v}… |
| `upToDate` | Você está na versão mais nova | You're on the latest version |
| `updateCheckFailed` | Não consegui procurar atualização | Couldn't check for updates |
| `settings` | Configurações | Settings |
| `settingsHelp` | Clique pra ligar ou desligar · arraste pra mudar a ordem | Click to turn on or off · drag to reorder |
| `notifyWaiting` / `notifyDone` / `notifySound` | Quando precisa de você / Quando termina / Com som | When a chat needs you / When a chat finishes / With sound |
| `noticesNeedChats` | Ligue o Orca ou o T3 pra receber avisos | Turn on Orca or T3 to get notifications |
| `checkForUpdate` | Procurar atualização | Check for updates |
| `chatsGroup` / `appearance` / `notices` | Chats / Aparência / Avisos | Chats / Appearance / Notifications |
| `compactMode` / `compactDetail` | Modo compacto / Só ícones e números | Compact mode / Icons and numbers only |
| `startWithWindows` | Iniciar com o Windows | Start with Windows |
| `language` / `automatic` | Idioma / Automático | Language / Automatic |
| `errors.empty` | Escreva uma resposta | Write a reply |
| `errors.orcaInvalid` | Resposta inválida do Orca | Invalid response from Orca |
| `errors.orcaUnknownChat` | Chat não encontrado no Orca | Chat not found in Orca |
| `errors.orcaRefused` | O Orca recusou a resposta | Orca rejected the reply |
| `errors.orcaUnreachable` | Não consegui falar com o Orca | Couldn't reach Orca |
| `errors.t3UnknownThread` | Thread não encontrada no T3 | Thread not found in T3 |
| `errors.t3Closed` | Abra o T3 Code para responder | Open T3 Code to reply |
| `errors.t3NeedsApp` | Responda no T3 | Reply in T3 |
| `errors.t3Refused` | O T3 recusou a resposta | T3 rejected the reply |
| `errors.t3Unreachable` | Não consegui falar com o T3 | Couldn't reach T3 |

---

### Task 1: Text tables (`src/i18n.ts`)

**Files:**
- Create: `src/i18n.ts`, `src/i18n.test.ts`

**Interfaces:**
- Produces:
  - `type Lang = "pt" | "en"`, `type LanguageSetting = "auto" | Lang`
  - `const languageNames: Record<Lang, string>` = `{ pt: "Português", en: "English" }`
  - `type Texts` (the table above; `en` is declared `const en: Texts` so a missing key fails `tsc`)
  - `setLang(next: unknown): boolean`: sets the current language, anything but `"pt"` becomes `"en"`; returns whether it changed. The module starts in `"pt"`.
  - `currentLang(): Lang`, `texts(): Texts`
  - `formatNumber(value: number, fractionDigits?: number): string` in the current locale
  - `localize(root: ParentNode): void`: for each element, `data-i18n` sets `textContent`, `data-i18n-title` sets `title`, `data-i18n-label` sets `aria-label`; values are keys of string entries of `Texts`; unknown keys are left alone. Also sets `document.documentElement.lang` to the locale.
  - `replyError(code: unknown): string`: `texts().errors[code]`, else `texts().sendFailed`.

- [ ] **Step 1: Write the failing tests** in `src/i18n.test.ts`. Each test that calls `setLang` restores `"pt"` in `afterEach`.

```ts
it("starts in Portuguese and switches", () => {
  expect(texts().settings).toBe("Configurações");
  expect(setLang("en")).toBe(true);
  expect(setLang("en")).toBe(false);
  expect(texts().settings).toBe("Settings");
  expect(currentLang()).toBe("en");
});
it("unknown language falls back to English", () => {
  setLang("es");
  expect(currentLang()).toBe("en");
  setLang(undefined);
  expect(currentLang()).toBe("en");
});
it("numbers follow the language", () => {
  expect(formatNumber(1.5, 1)).toBe("1,5");
  expect(formatNumber(1234)).toBe("1.234");
  setLang("en");
  expect(formatNumber(1.5, 1)).toBe("1.5");
  expect(formatNumber(1234)).toBe("1,234");
});
it("words reply errors, known or not", () => {
  expect(replyError("orcaUnknownChat")).toBe("Chat não encontrado no Orca");
  setLang("en");
  expect(replyError("t3Closed")).toBe("Open T3 Code to reply");
  expect(replyError("somethingNew")).toBe("Couldn't send");
  expect(replyError(undefined)).toBe("Couldn't send");
  expect(replyError("constructor")).toBe("Couldn't send");
});
it("fills marked elements", () => {
  document.body.innerHTML = `<div data-i18n="nothingPlaying"></div><button data-i18n-label="next" data-i18n-title="windowsVolume"></button><i data-i18n="nope">kept</i>`;
  setLang("en");
  localize(document);
  expect(document.querySelector("div")!.textContent).toBe("Nothing playing");
  expect(document.querySelector("button")!.getAttribute("aria-label")).toBe("Next");
  expect(document.querySelector("button")!.title).toBe("Windows volume");
  expect(document.querySelector("i")!.textContent).toBe("kept");
  expect(document.documentElement.lang).toBe("en-US");
});
it("every key used in the HTML files exists as a string in both tables", () => {
  // read index.html and panel.html with node:fs, collect data-i18n, data-i18n-title, data-i18n-label values
  // for each key and each language: typeof texts()[key] === "string"
});
it("both tables have the same shape", () => {
  // walk pt and en recursively: same keys, same typeof at every leaf
});
```

- [ ] **Step 2: Run** `npx vitest run src/i18n.test.ts`. Expected: FAIL, module not found. (The HTML-keys test passes trivially until Tasks 4 and 5 add the attributes; that is fine.)
- [ ] **Step 3: Implement `src/i18n.ts`** with the table above. Import the key types with `import type { Accent, ObsIssue, Widget } from "./render"`. Cache one `Intl.NumberFormat` per locale and fraction-digit count.
- [ ] **Step 4: Run** `npx vitest run src/i18n.test.ts`. Expected: PASS.

### Task 2: Bar texts through the table (`src/render.ts`)

**Files:**
- Modify: `src/render.ts`, `src/render.test.ts`, `src/widgets.test.ts`

**Interfaces:**
- Consumes: `texts()`, `formatNumber()`, `Lang` from Task 1.
- Produces:
  - `BarSettings` gains `lang: Lang`.
  - `chipTitle(chip: Chip): string`: the trimmed title, or `texts().untitled` when empty.
  - `widgetLabels`, `accentNames`, `sectionTitles` and `OBS_ISSUE_TITLES` constants are removed; callers read `texts().widgets`, `texts().accents`, etc. `panelSections`, `orcaTexts`, `rowTime`, `ago`, `updateTooltip`, `renderMic`, `renderObs`, `formatRate`, `formatMemory`, `formatOnline` keep their signatures and read the current language when called.
  - `rowTime` decides by minutes, not by comparing the label with "agora".

- [ ] **Step 1: Add failing English tests** next to the existing Portuguese ones (which stay untouched and must keep passing). `afterEach(() => setLang("pt"))`.

```ts
// render.test.ts
it("English times", () => {
  setLang("en");
  expect(ago(59_000, 0)).toBe("now");
  expect(rowTime(chip("waiting", NOW - 30_000), NOW)).toBe("now");
  expect(rowTime(chip("waiting", NOW - 12 * 60_000), NOW)).toBe("waiting 12 min");
  expect(rowTime({ ...chip("done", NOW), failed: true }, NOW)).toBe("failed just now");
  expect(rowTime({ ...chip("done", NOW - 5 * 60_000), failed: true }, NOW)).toBe("failed 5 min ago");
});
it("English counters", () => {
  setLang("en");
  expect(orcaTexts({ waiting: 1, working: 7, done: 2, overdue: false }, false)).toEqual({ waiting: "1 waiting for you", working: "7 running", done: "2 finished" });
  expect(orcaTexts({ waiting: 0, working: 0, done: 1, overdue: false }, false).done).toBe("1 finished");
});
it("English sections and numbers", () => {
  setLang("en");
  expect(panelSections([chip("waiting", NOW), chip("done", NOW)]).map((s) => s.title)).toEqual(["Waiting for you", "Finished"]);
  expect(formatMemory(1536)).toBe("1.5 GB");
  expect(formatRate(1.5 * 1024 * 1024, false)).toBe("1.5 MB/s");
  expect(formatOnline(1234)).toBe("1,234");
});
it("untitled chats get a name in the current language", () => {
  expect(chipTitle({ ...chip("working", NOW), title: "  " })).toBe("Sem título");
  setLang("en");
  expect(chipTitle({ ...chip("working", NOW), title: "" })).toBe("Untitled");
  expect(chipTitle({ ...chip("working", NOW), title: "Loja" })).toBe("Loja");
});
// widgets.test.ts
it("tooltips follow a language change on the next render", () => {
  const el = document.createElement("button");
  renderMic(el, true);
  expect(el.title).toBe("Microfone mutado. Clique pra desmutar.");
  setLang("en");
  renderMic(el, true);
  expect(el.title).toBe("Microphone muted. Click to unmute.");
  expect(el.getAttribute("aria-label")).toBe("Microphone muted. Click to unmute.");
});
it("English update tooltip", () => {
  setLang("en");
  expect(updateTooltip("0.4.0", null)).toBe("Version 0.4.0 is available. Click to update now.");
  expect(updateTooltip("0.4.0", "- a\n- b\n- c\n- d\n- e\n- f\n- g")).toBe("Version 0.4.0 is available\n\n• a\n• b\n• c\n• d\n• e\n…and 2 more\n\nClick to update now.");
});
it("English OBS tooltips", () => {
  setLang("en");
  // connected and idle: "OBS is open. Click to bring it up."; live: "Click to open OBS."; not connected, no issue: the serverOff text
});
```

- [ ] **Step 2: Run** `npm test`. Expected: the new tests FAIL, the old ones pass.
- [ ] **Step 3: Change `src/render.ts`** as described under Produces. The three module-level `Intl.NumberFormat("pt-BR")` constants go; use `formatNumber`.
- [ ] **Step 4: Run** `npm test`. Expected: PASS, old and new. `npx tsc --noEmit` still fails in `main.ts`/`panel.ts` on the removed constants until Tasks 4 and 5.

### Task 3: Native side

**Files:**
- Create: `src-tauri/src/i18n.rs`
- Modify: `src-tauri/src/config.rs`, `agents.rs`, `orca.rs`, `t3.rs`, `lib.rs`, `src-tauri/Cargo.toml`

**Interfaces:**
- Produces (Rust):
  - `config::Language { Auto, Pt, En }`, serde lowercase, `Default = Auto`; `Config.language: Language` with a lenient deserializer.
  - `i18n::Lang { Pt, En }`, serde lowercase, `Default = En`.
  - `i18n::from_langid(langid: u16) -> Lang`: primary language (`langid & 0x3ff`) `0x16` is `Pt`, else `En`.
  - `i18n::system() -> Lang`: `from_langid(GetUserDefaultUILanguage())` (`windows::Win32::Globalization`).
  - `i18n::resolve(setting: Language, system: Lang) -> Lang`; `i18n::current(setting: Language) -> Lang`.
  - `i18n::notice_title(lang: Lang, kind: NoticeKind, title: &str) -> String`; an empty or blank `title` becomes "Sem título" / "Untitled". Wording: `{title} precisa de você` / `{title} needs you`; `{title} falhou` / `{title} failed`; `{title} terminou` / `{title} finished`.
  - `i18n::menu_settings(lang) -> &'static str` ("Configurações…" / "Settings…"), `i18n::menu_quit(lang)` ("Sair" / "Quit").
  - `agents::Notice.title` now holds the chat's trimmed title, unworded. `agents::visible_chips` puts the trimmed title in `Chip.title`, possibly empty. `NO_TITLE` and `display_title` go.
  - `agents::ReplyError`, `Serialize` with `rename_all = "camelCase"`: `Empty, OrcaInvalid, OrcaUnknownChat, OrcaRefused, OrcaUnreachable, T3UnknownThread, T3Closed, T3NeedsApp, T3Refused, T3Unreachable`. These serialize to the `errors.*` keys of the text table.
  - `orca::parse_send_result`, `orca::send_reply`, `t3::send_reply` and the `reply` command return `Result<(), ReplyError>`; `t3::send_error` returns `ReplyError`.
  - `BarSettings.lang: Lang` (JSON key `lang`), filled by `bar_settings` with `i18n::current(config.language)`.
  - `check_update` keeps `Result<Option<String>, String>`; the error text becomes the constant `"update_check_failed"` (the frontend words the failure itself).
- Consumed by Tasks 4 and 5: the `lang` field in the `settings` event and in `snapshot.settings`; `language` in the config object of `get_settings`/`set_settings`; reply rejections as the camelCase code string.

- [ ] **Step 1: Write the failing tests.**

```rust
// i18n.rs
#[test] fn portuguese_windows_is_pt() {
    assert_eq!(from_langid(0x0416), Lang::Pt); // pt-BR
    assert_eq!(from_langid(0x0816), Lang::Pt); // pt-PT
    assert_eq!(from_langid(0x0409), Lang::En); // en-US
    assert_eq!(from_langid(0x0C0A), Lang::En); // es-ES
    assert_eq!(from_langid(0), Lang::En);
}
#[test] fn auto_follows_windows_and_a_choice_wins() {
    assert_eq!(resolve(Language::Auto, Lang::Pt), Lang::Pt);
    assert_eq!(resolve(Language::Auto, Lang::En), Lang::En);
    assert_eq!(resolve(Language::En, Lang::Pt), Lang::En);
    assert_eq!(resolve(Language::Pt, Lang::En), Lang::Pt);
}
#[test] fn notices_in_both_languages() {
    assert_eq!(notice_title(Lang::Pt, NoticeKind::Waiting, "Loja"), "Loja precisa de você");
    assert_eq!(notice_title(Lang::Pt, NoticeKind::Done, "Loja"), "Loja terminou");
    assert_eq!(notice_title(Lang::Pt, NoticeKind::Failed, "Loja"), "Loja falhou");
    assert_eq!(notice_title(Lang::En, NoticeKind::Waiting, "Loja"), "Loja needs you");
    assert_eq!(notice_title(Lang::En, NoticeKind::Done, "Loja"), "Loja finished");
    assert_eq!(notice_title(Lang::En, NoticeKind::Failed, "Loja"), "Loja failed");
    assert_eq!(notice_title(Lang::Pt, NoticeKind::Waiting, " "), "Sem título precisa de você");
    assert_eq!(notice_title(Lang::En, NoticeKind::Waiting, ""), "Untitled needs you");
}
#[test] fn lang_serializes_lowercase() { /* serde_json::to_value(Lang::Pt) == "pt" */ }
// config.rs
#[test] fn language_defaults_to_auto() { /* Config::default().language == Language::Auto; a file without the key loads Auto */ }
#[test] fn language_round_trips() { /* save En, load En; file text contains language = "en" */ }
#[test] fn unknown_language_keeps_other_settings() {
    // "language = \"es\"\ncompact = true\n" -> Auto, compact true
    // "language = 3\naccent = \"roxo\"\n" -> Auto, accent "roxo"
    // "language = \" PT \"\n" -> Pt
}
// agents.rs / orca.rs: change expectations of the existing notice tests to the bare title:
//   title: "Loja".into() in place of "Loja falhou", "Loja precisa de você", "Loja terminou"
//   transitions_empty_title: notices[0].title == ""
//   empty_title chip: chips[0].title == ""
// agents.rs
#[test] fn reply_errors_are_codes() {
    assert_eq!(serde_json::to_value(ReplyError::OrcaUnknownChat).unwrap(), "orcaUnknownChat");
    assert_eq!(serde_json::to_value(ReplyError::T3UnknownThread).unwrap(), "t3UnknownThread");
    assert_eq!(serde_json::to_value(ReplyError::Empty).unwrap(), "empty");
}
// orca.rs: parse_send_error -> Err(ReplyError::OrcaUnknownChat), Err(ReplyError::OrcaRefused); parse_send_garbage -> Err(ReplyError::OrcaInvalid)
// t3.rs: send_errors -> T3UnknownThread, T3Closed, T3NeedsApp, T3Refused; live test -> Err(ReplyError::T3UnknownThread)
// lib.rs
#[test] fn bar_settings_carry_the_chosen_language() {
    let mut config = Config::default();
    config.language = config::Language::Pt;
    assert_eq!(bar_settings(&config).lang, i18n::Lang::Pt);
    config.language = config::Language::En;
    assert_eq!(serde_json::to_value(bar_settings(&config)).unwrap()["lang"], "en");
}
```

- [ ] **Step 2: Run** `cargo test --manifest-path src-tauri/Cargo.toml`. Expected: does not compile (missing items).
- [ ] **Step 3: Implement.** Add `"Win32_Globalization"` to the `windows` features. In `lib.rs`: `mod i18n;`; `show_menu` and `notify` read `i18n::current(settings(&app).language)` when called, so a change applies to the next menu and the next notice; `reply` returns `ReplyError::Empty` for blank text.
- [ ] **Step 4: Run** `cargo test --manifest-path src-tauri/Cargo.toml`. Expected: PASS.

### Task 4: Bar window

**Files:**
- Modify: `src/main.ts`, `index.html`

**Interfaces:**
- Consumes: `setLang`, `localize`, `texts` (Task 1); `BarSettings.lang` (Tasks 2, 3).

- [ ] **Step 1:** In `index.html` mark the static texts: `#update` gets `data-i18n="update"`; the three media buttons get `data-i18n-label="previous"`, `"playPause"`, `"next"` (keep the Portuguese text and labels in the file as the pre-script fallback).
- [ ] **Step 2:** In `src/main.ts` keep the last mic, OBS, screen and update state (offer, or the version being installed) in module variables. `showSettings` calls `setLang(settings.lang)`, then `localize(document)`, then re-renders every widget from the kept state, so a language change needs no native event. The update pill text comes from `texts().update` / `texts().updating` / `texts().installingVersion`.
- [ ] **Step 3: Run** `npm test` and `npx vitest run src/i18n.test.ts` (the HTML-keys test now covers `index.html`). Expected: PASS.

### Task 5: Panel and the selector

**Files:**
- Modify: `src/panel.ts`, `panel.html`, `src/panel.css` only if three options do not fit the existing `.segment`.

**Interfaces:**
- Consumes: Tasks 1 to 3. `Config` in `panel.ts` gains `language: LanguageSetting`.

- [ ] **Step 1:** In `panel.html` mark: `.media-empty` `data-i18n="nothingPlaying"`; the three `.ctl` buttons `data-i18n-label`; `.media-volume-label` `data-i18n="windowsVolume"`; `.media-volume` `data-i18n-title="windowsVolumeHint"`; `#m-volume` `data-i18n-label="windowsVolume"`.
- [ ] **Step 2:** Every literal in `panel.ts` reads from `texts()` (see the table). Row titles use `chipTitle(chip)`. Reply failures show `replyError(error)`. A failed update check shows `texts().updateCheckFailed` whatever the rejection carries.
- [ ] **Step 3:** Add the selector: a group titled `texts().language`, placed after "Aparência", built like `monitorChoice` (`role="radiogroup"`, `aria-label` = `texts().language`) with three options in this order: `["auto", texts().automatic]`, `["pt", languageNames.pt]`, `["en", languageNames.en]`. Choosing one calls `save({ ...current, language: value })`.
- [ ] **Step 4:** Language at start: `setLang(snapshot.settings.lang)` then `localize(document)` before the first render. On change: listen to the `settings` event (it carries `lang`); when `setLang` returns true, call `localize(document)`, forget the cached reply boxes and section structure of the chat rows, and re-render the open view.
- [ ] **Step 5: Run** `npm test` and `npm run build`. Expected: tests PASS; `tsc` clean (no unused imports left from the removed constants); Vite builds both pages.

### Task 6: README and full check

**Files:**
- Modify: `README.md`

- [ ] **Step 1:** In the Configurações list add a line for the language (Automático segue o idioma de exibição do Windows; Português ou English). In the `config.toml` sample add `language = "auto"`.
- [ ] **Step 2: Run** `npm test`, `npm run build`, `cargo test --manifest-path src-tauri/Cargo.toml`. Expected: all PASS.
- [ ] **Step 3:** Search for leftovers: no Portuguese literal shown to the user remains outside `src/i18n.ts`, `src-tauri/src/i18n.rs`, tests and the dev-only demo chips in `main.ts`.
- [ ] **Step 4:** Run the app (`npm run tauri dev`): open Settings, switch Automático → English → Português and watch the bar, the open panel and the right-click menu change at once.
