# Gyre at work

Use the MSI for the PC's architecture to install for everyone. The setup program installs for one user, and stops when the MSI has put Gyre there already. Test policies on a small group first.

## Group Policy

Copy `tools/policy/Gyre.admx` into PolicyDefinitions and the matching Gyre.adml from en-US or fr-FR into its language folder. Look for Gyre under Administrative Templates. Policies use `Software\Policies\Gyre` under the machine or user hive.

Use **No updates** if you distribute releases yourself. **No new modules** keeps the tools already installed. **No internet at all** limits device discovery to the local network and disables online features. Check network rules separately for other programs you run.

## Supply modules from a folder

On a connected PC run this in the folder containing Gyre.

```powershell
.\gyre.exe modules save D:\modules ffmpeg upscale
```

Copy the prepared folder to a share that users can read. Set **Modules from a folder** to that location. Leave new modules allowed if users need to install them from the share. Try one conversion on a disconnected PC before rolling out.
