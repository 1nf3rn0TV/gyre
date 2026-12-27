# Right click and auto start

Open **Settings** to choose which Explorer commands to add and whether Gyre starts when you sign in. Setup also offers these choices.

## Open in Gyre

Turn on **Right click menu**. Under **What a right click shows**, choose **Convert, Tools and Actions** for submenus or **Only the wheel** for a single entry. Select several files first to use them together. The integration also adds commands to the desktop, Send to and Open with.

On Windows 11 the entry is under *Show more options*. Shift + right click goes straight there.

It is added for your user only, so no admin rights are needed. It lives at `HKEY_CURRENT_USER\Software\Classes\*\shell\Gyre`.

## Start with Windows

Turn on **Start with Windows** and Gyre waits in the tray after you sign in, without opening a window. The entry is called `Gyre` at `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`. You can also turn it off in Task Manager, under Startup apps.

If you move Gyre to another folder, start it once from there. Both entries follow to the new place.

## Why Gyre does not run as administrator

Windows does not let a normal program, such as Explorer, drop files on a program that runs as administrator. A wheel with admin rights could not receive anything you drag.

So Gyre always runs with normal rights. When a result has to go into a protected folder, Windows shows its own admin question for that one file.

## Pause

**Pause** in the tray menu stops the wheel until you turn it back on. Use it for games or drawing programs where you hold the mouse button and press Shift a lot.
