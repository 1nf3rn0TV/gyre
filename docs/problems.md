# Fixing problems

Most problems have a short answer. If yours is not here, [open an issue](https://github.com/1nf3rn0TV/gyre/issues).

## The wheel does not open

- Start dragging first, then press the key. Holding Shift before you pick the file up does something else in Explorer.
- Look for Gyre in the tray. If it is not there, start it. If the menu says it is paused, turn **Pause** off.
- If the window you drag from runs as administrator, Windows keeps normal programs from taking part. Start that program normally.

## Video and sound are missing

Open [Modules](modules.md) and check that FFmpeg is ready. Try a short clip and check the log if the job fails.

## A format I want is not on the wheel

With several files, only formats that work for all of them are shown. Drag one file to see everything it can become.

## Open in Gyre is not in the menu

On Windows 11, choose *Show more options* first, or use Shift + right click. If it is not there either, turn the switch in Settings off and on again.

## Nothing gets smaller

Many files are already packed as tightly as their format allows. Try **Half size**, or convert a picture to WebP or AVIF.

## A skin shows an error

The message says which line is wrong. Press **Copy fix prompt** and send it to the AI chat that wrote the skin, or read [Make a skin](skins.md).

## Report a problem

Under **Settings > About**, choose **Open the log** to investigate or **Report a problem** to prepare a GitHub issue. Review the form before posting it publicly. Say what you did, what you expected and what happened. Add your Windows version and, if it helps, the last lines of `%APPDATA%\Gyre\problems.txt`. Read them first and remove anything private.
