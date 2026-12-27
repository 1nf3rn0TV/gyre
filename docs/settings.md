# Settings and files

Settings and skins live in your profile. Downloaded tools and pictures normally stay on this PC.

## Saving

Open **Settings > Saving** to choose a destination and a file name pattern. Try `{name} web` to add a suffix. Check [watched folders](watched-folders.md) separately, especially rules that replace originals.

Choose **Next to the file** to keep originals. **Replace the file** changes that behaviour. You can also ask for a destination each time or send results to one folder. **Things from the web** sets where browser drops are saved first.

## Updates and messages

Under **General**, choose **Automatic**, **Tell me first** or **Off**. Messages from the maker have a separate switch. See [Privacy](privacy.md) for what goes online.

## Notes and floating windows

A sticky note is a Markdown file. By default it lives in the Gyre notes folder under Documents. Set a different folder in **Sticky notes**. The **Bring them back** switches for notes and floating windows work independently. Floating windows can also have a taskbar button and a starting volume.

## Restore defaults

Open **Backup** to restore settings. This leaves skins, slices, notes, devices and watched folders in place. Choose **Take it back** if you change your mind.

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
