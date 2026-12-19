# Languages — design

Date: 2026-12-19. Approved by the requester in conversation.

## Intent

The app speaks only Portuguese. The requester wants it to speak more than one language, with a selector, and to follow the Windows display language by default. The why is the builder's reading, not stated: the repository is public and people who do not read Portuguese should be able to use it.

## What it does

- Two languages: Português and English.
- Settings gets a group "Idioma" / "Language" with one segmented choice: `Automático | Português | English`. The two language names are never translated, so someone stuck in the wrong language can still find theirs.
- Automático is the default, also for existing installs. Windows display language in Portuguese gives Portuguese; any other display language gives English. It reads the display language (Windows Settings › Time & language), not the regional format or the keyboard.
- A change applies at once, without a restart: the bar, the open panel, the right-click menu and the next Windows notices.
- Numbers follow the language: `1,5 GB` in Portuguese, `1.5 GB` in English.
- Proper names stay: Orca, T3 Code, Screen, OBS, REC, LIVE, CPU, RAM, GPU, online.
- `config.toml` gets `language = "auto"` (or `"pt"`, `"en"`). An unknown value counts as `"auto"` and must not reset the other settings.

## Non-goals

- The update notes in the "↑ Atualizar" tooltip come from `CHANGELOG.md`, written in Portuguese. They stay Portuguese in every language.
- The installer, README and CHANGELOG stay as they are, apart from the README documenting the new setting.
- No third language now. Adding one later must be one more table, not a redesign.
- Config identifiers stay Portuguese (`accent = "azul"`); only what is shown changes.

## Approaches

1. **Tables in the frontend, language decided natively (chosen).** The native side reads the Windows display language, resolves `auto` and sends the resolved language with the bar settings it already publishes. Every screen text sits in one typed table per language in the frontend. The native side keeps only what it shows itself: three notice titles and two menu items. Errors from replying cross as codes and the frontend words them.
2. **Language decided in the webview (`navigator.language`).** Less native code, but notices and the menu are native and would need the language sent back to them; two sources of truth.
3. **An i18n library (i18next or similar).** Plural rules and loading we do not need for about 110 texts and two languages; a new dependency in a bar that is kept light.

The requester handed over the how; approach 1 is the builder's call.

## The builder's calls

- Language codes are `pt` and `en`; number locales are `pt-BR` and `en-US`.
- An untitled chat ("Sem título" / "Untitled") is worded by the frontend and by the notice, not stored in the chip. Chips no longer change with the language.
- Static HTML text is marked with `data-i18n`, `data-i18n-title` and `data-i18n-label` and filled at start and on every language change. A test checks that every key used in the two HTML files exists.
- The English table is typed against the Portuguese one, so a missing text fails the build.
- Version and CHANGELOG are not touched; that happens at release.
