# Uninstall

Gyre is one folder. Take its entries out of Windows, then delete it.

1. Open a terminal in Gyre's folder and run this. It removes the right click entry and auto start:

```powershell
.\gyre.exe --remove
```

2. Right click the tray icon and choose **Quit**.
3. Delete the folder with `gyre.exe`.
4. Delete your settings and skins, if you do not want to keep them:

```powershell
Remove-Item -Recurse "$env:APPDATA\Gyre", "$env:LOCALAPPDATA\Gyre"
```

Nothing else is left behind. Files you made with Gyre stay where they are.
