# Getting started

Gyre is a small Windows app. While you drag a file, press a key and a wheel opens under your pointer. Drop the file on a slice and it is converted, shrunk, moved or copied right there.

## Install it

1. Download the zip from the [latest release](https://github.com/1nf3rn0TV/gyre/releases/latest).
2. Unpack it to a folder you want to keep, such as `C:\Users\you\Apps\Gyre`.
3. Start `gyre.exe`.

There is no installer and Gyre never asks for admin rights to run. It needs Windows 10 version 1903 or newer, 64 bit, and a graphics card that supports Direct3D 11.

> **Windows may show a blue "Windows protected your PC" window.** New releases are not signed yet, and Windows shows this for any program it has not seen often. You can check your download with the steps in [Code signing](signing.md), then choose *More info* and *Run anyway*.

## Open your first wheel

1. Pick up any photo on your desktop with the mouse and keep holding the button.
2. Press Shift. The wheel opens.
3. Move to **PNG**, or any other slice, and let go.

The new file appears beside the old one. The original is never changed.

## Turn on what you like

Open Gyre from its icon in the tray, then go to **Settings**:

- **Right click menu** adds *Open in Gyre* to every file.
- **Start with Windows** keeps Gyre ready in the tray.

Both are off until you turn them on. [Right click and auto start](windows.md) says what each one changes.

## Video and sound

Images work right away. To convert video and sound, Gyre uses FFmpeg, a free program that is not included. Install it with one line:

```powershell
winget install Gyan.FFmpeg
```

Then quit Gyre from the tray and start it again. You can also put `ffmpeg.exe` and `ffprobe.exe` in the same folder as `gyre.exe`.
