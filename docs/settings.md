# Settings and files

Settings and skins live in your profile. Downloaded tools and pictures normally stay on this PC.

## Saving

Open **Settings > Saving** to choose a destination and a file name pattern. Try `{name} web` to add a suffix. Check [watched folders](watched-folders.md) separately, especially rules that replace originals.

## Where things are

| What | Where |
|---|---|
| Your settings and changes to skins | `%APPDATA%\Gyre\settings.toml` |
| Skins you added | `%APPDATA%\Gyre\skins` |
| Problems, for bug reports | `%APPDATA%\Gyre\problems.txt` |
| Prepared skins, so they load fast | `%LOCALAPPDATA%\Gyre\shaders` |

*Skins folder* in the tray menu opens the second one. You can delete the prepared skins at any time. Gyre makes them again.

## Keep everything in one folder

Put an empty file called `portable.txt` beside `gyre.exe`. Gyre then keeps its settings and skins in a `data` folder beside it and keeps modules there too. This is handy on a USB stick.

## The tray icon

Click the icon to open Gyre. Right click it for the menu: open Gyre, open the skins folder, switch the right click menu and auto start on or off, pause, or quit.

## Command line

| Command | What it does |
|---|---|
| `gyre.exe` | Starts Gyre and opens its window |
| `gyre.exe --quiet` | Starts it in the tray |
| `gyre.exe --open "C:\photo.jpg"` | Opens the wheel for a file |
| `gyre.exe --remove` | Takes the right click entry and auto start out of Windows |
