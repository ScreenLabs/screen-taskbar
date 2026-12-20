# Vibrance per game

## Intent

The owner has a separate app, Vibrance, that gives each game its own screen colors (digital vibrance,
brightness, contrast, gamma) and takes them off when the game leaves the screen. The owner wants the
same thing inside Taskbar, close to that app's screens, in Taskbar's dark look.

## Decided with the owner

- A new **Vibrance** item on the bar opens a panel with a switch, one card per game and "Adicionar jogo".
- It ships turned off. Nobody's colors change until they turn it on and add a game.
- When the game leaves the screen, the colors that were there before come back, not a fixed "neutral".
- Games already set up in the Vibrance app are imported the first time.
- If the Vibrance app is open, Taskbar keeps its hands off the colors and says so.
- It never opens, reads or messages a game's process. Anti-cheat safety is the hard rule here.

## Approaches

1. **Inside Taskbar's own process (chosen).** One thread owns the display calls. Nothing new to install,
   and turned off it sleeps on a channel.
2. Ship the Vibrance app next to Taskbar and talk to it. Two processes, two update paths.
3. Windows color profiles per game. No digital vibrance, and switching them is slow.

## Design

### Which game is on screen

- Every 200 ms, only while turned on with at least one game: foreground window, its pid, and the exe
  name from `processes::names()` (no process handle). The name is looked up again only when the
  foreground window changes.
- Taskbar's own windows, the Windows taskbar and menus keep the game's colors, so a profile can be
  tuned with the game behind the panel. Minimizing or closing the game ends that.
- Moving a slider only changes the screen while that same game is on it. With no game on screen the new
  value is saved and nothing else: the Windows desktop never changes color.

### Colors

- Digital vibrance goes through the GPU driver: NVAPI on NVIDIA, ADL on AMD, per monitor. Other GPUs
  get brightness, contrast and gamma only, and the panel says so.
- Brightness, contrast and gamma are one gamma ramp on the monitor the game is on. When all three are
  at their defaults the ramp already on that monitor stays.
- Before the first change the current level and ramp are saved to `vibrance-restore.json`. They are put
  back when the game leaves, when the switch goes off and when Taskbar quits. If Taskbar died in the
  middle, the next start puts them back from the file.
- Every 3 s with a game on screen the values are read back and written again if something reset them.
- If Windows refuses a ramp, the panel says so and it is not retried until the values change.

### The Vibrance app

- Its single-instance mutex tells whether it is open. While it is, Taskbar forgets what it was holding
  and changes nothing.
- First run: games come from `%APPDATA%\Vibrance\config.ini`, with the switch still off.

### Data

- `%APPDATA%\taskbar\vibrance.json`: `enabled` and the games (`name`, `exe`, `icon` as a PNG data URL,
  `color`). Separate from `config.toml` because the settings panel writes that file whole.
- Adding: a list of open windows, or a file picker for the `.exe`. Riot and Minecraft launchers are
  swapped for the game's real exe. The icon comes from the window class or the picked file; without
  one the card shows the first letter.
- Sharing uses the Vibrance app's text format, so codes work both ways:
  `vibrance:<exe>/<vibrance>/<brightness>/<contrast>/<gamma>/<name>`. The clipboard is read once when
  the panel opens, and a valid code shows up as an import card.

### Bar

- Icon only, lit while turned on, with the game's name in the tooltip. Hiding the item also stops the
  colors, so they never change with no visible switch.

## Left out

- The global Ctrl+Alt+V shortcut, which would clash with the Vibrance app.
- Unlocking the Windows gamma range in the registry: needs admin and a restart.
