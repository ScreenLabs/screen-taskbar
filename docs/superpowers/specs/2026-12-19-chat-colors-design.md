# Chat counter colors

## Intent

On the bar, "rodando" and "terminou" share the bar's text color, so they are hard to tell apart.
The owner wants to pick a color for each chat counter: waiting, working, done.

## Decided with the owner

- Defaults stay as today: waiting orange (`#ffb02e`), working and done in the bar's text color.
- Each counter can be set to another color.

## Approaches

1. **Swatches under the Chats pieces (chosen).** Clicking Chats in Settings already opens its
   pieces; three rows (Esperando, Rodando, Terminou) follow, each with the accent swatches.
2. A new "Cores dos chats" group under Aparência. Farther from the thing it colors.
3. Custom hue slider per counter. More control, three sliders make the screen long; left out.

## Design

- Config `[chat_colors]` with `waiting`, `working`, `done`. Each value is `padrao` or an accent name
  (`azul`, `verde`, `roxo`, `rosa`, `laranja`, `vermelho`, `ciano`, `amarelo`); a `#rrggbb` is also
  accepted from the file. Unknown values fall back to `padrao` without touching other settings.
- `padrao` means today's color for that counter.
- The bar gets the three values in `BarSettings.chatColors` and sets CSS variables on `#orca`
  (`--c-waiting`, `--c-working`, `--c-done`); the waiting dot follows the waiting color.
- An overdue waiting chat stays red whatever color is picked.
- The settings rows use the existing swatch look; the custom swatch is not offered here.
