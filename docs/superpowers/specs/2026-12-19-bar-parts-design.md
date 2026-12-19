# Bar parts: turn each piece of each item on or off

## Intent

The owner wants the bar set up exactly his way. Today the only control is the global
**Modo compacto**, which strips every word at once (CPU, RAM, "online", "rodando", the song
title). He wants, for example, "CPU 12%" and "RAM 40%" written out, the Screen count without
the word "online", and the chats counter "· 1" instead of "· 1 rodando". He asked for full
granularity: every piece of every item, not one switch per item.

## Goals

- Every item on the bar is made of named pieces, and each piece can be turned on or off.
- The change shows on the bar immediately, like every other setting.
- Settings show the selected item assembled as it will look, and a click on a piece toggles it.
- Works in Portuguese and English.

## Non-goals

- Renaming words or typing custom text.
- Changing the order of pieces inside an item (item order already exists).
- New items or new data sources.

## Anti-goals

- An item that is turned on but shows nothing.
- A settings screen that needs scrolling through dozens of switches to find one piece.
- Losing how an existing user's bar looks after the update.

## Approaches considered

1. **Click the item (chosen by the owner).** In the mini bar at the top of Settings, a click on
   an item selects it; below, the item appears assembled from its pieces, each one a button.
   A click on a piece turns it on or off, and a preview line shows the result. The item's own
   "show on the bar" switch lives there too.
2. **List of switches.** A "Peças" section with every item and one switch per piece. Everything
   visible, but around 25 rows.
3. **Right-click on the real bar** to hide a piece. Fast, but hard to discover and needs a second
   place to bring pieces back.

## Pieces

Part ids are stable strings, stored in config. Pieces marked *fixed* cannot be turned off; they
are what the item is.

| Item | Pieces (default on unless noted) |
|---|---|
| Chats | `orca.waiting`, `orca.waiting.word`, `orca.working`, `orca.working.word`, `orca.done`, `orca.done.word` |
| Screen | `screen.icon`, number (fixed), `screen.word` |
| CPU e RAM | `cpu`, `cpu.word`, `cpu.icon` (off), `ram`, `ram.word`, `ram.icon` (off); numbers fixed |
| GPU | `gpu.word`, `gpu.icon` (off); number fixed |
| Rede | `net.arrows`, `net.down`, `net.up`, `net.unit` ("KB/s", "MB/s"; off shows the MB number alone, as compact does today) |
| Música | `media.note` (note or dancing bars), `media.title`, `media.buttons` |
| OBS | `obs.label` ("LIVE"/"REC"), `obs.time` |
| Bandeja | icon (fixed), `tray.count` |
| Mic | icon only, no pieces |

- A counter piece (`orca.waiting`, `orca.working`, `orca.done`) off means that counter never
  shows. Its `.word` piece off means the number shows alone ("· 1").
- The waiting dot belongs to `orca.waiting`.
- A `.word` piece whose parent counter is off is shown disabled in Settings.
- `cpu` and `ram` split the "CPU e RAM" item: either can be hidden on its own.
- The last lit piece of an item cannot be turned off; Settings refuses the click and points to
  the item's "show on the bar" switch instead. CPU e RAM counts `cpu` and `ram` for this.
- Words that the bar measures today (net rates' min width) shrink when their words or arrows
  are off, as compact mode does now.

## Config

- New key `parts`: a table of part id to bool, holding only what differs from the default:
  `[parts]` / `"screen.word" = false`. Unknown ids are dropped on load. Missing ids use the
  default from the table above.
- `compact` is retired. On load, `compact = true` with no `[parts]` table becomes the
  equivalent parts: every `.word` off, `cpu.icon`, `ram.icon`, `gpu.icon` on, `media.title` off,
  `net.unit` off, net arrows kept. The file is rewritten without `compact` on the next save.
- The bar receives the merged parts map in `BarSettings` (replacing `compact`).

## Settings screen

- Mini bar: click selects an item (highlighted) instead of toggling it; drag still reorders.
  Items turned off still look dimmed in the mini bar.
- Under the mini bar, the selected item's editor:
  - its name and a "Mostrar na barra" switch (the old click-to-toggle);
  - its pieces in bar order, each a toggle button styled like the bar (lit when on, dim and
    struck when off), with sample values ("128", "12%", "Música que toca");
  - fixed pieces drawn but not clickable.
- Nothing selected when Settings opens: the editor shows a one-line hint
  ("Clica num item pra escolher o que aparece").
- The **Modo compacto** switch is removed from Aparência.

## Left to the builder

- Exact styling of the piece buttons, within the current panel look.
- How the bar hides a piece (class per piece, `hidden`, CSS) as long as `applyFit` still measures
  real widths.
- Keyboard: piece buttons are real buttons, reachable by Tab, toggled by Enter/Space.
