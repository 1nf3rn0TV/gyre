# Let an AI agent use Gyre

Gyre 0.4.0 and later includes an MCP server. You can ask Claude, Codex, Cursor, Antigravity and other AI apps to work on files on your PC. Your AI app can see what it reads.

![Settings, AI agents: every AI app on this PC has a button to add Gyre](../news/agents.webp)

## Add Gyre to your AI

Install Gyre first, then choose one method.

**With a click.** Open **Settings > AI agents** in Gyre and press **Add** next to your AI app, or **Add to all**.

**With a command.** Turn on **In every console** in **Settings > General**, open a new terminal and type:

```powershell
gyre mcp add
```

This adds Gyre to all supported apps it finds. To connect just one, run `gyre mcp list` for the names and use one of them, for example `gyre mcp add antigravity`. **Copy the command** in **Settings > AI agents** gives you a PowerShell command that works without changing your PATH.

**With a prompt.** Press **Copy the prompt** to set up all detected apps through an AI with terminal access. For a single app, paste this instead.

```
Connect Gyre to this app only. Run gyre mcp list, then gyre mcp add followed by this app’s ID. If Gyre is missing from PATH, look under %LOCALAPPDATA%\Programs\Gyre. Keep my other settings. Tell me how to reload and test what_can_gyre_do for PNG.
```

Then let the app read its settings again: start a new session in Claude Code, Codex or Gemini CLI, restart Cursor or Antigravity, reload the window in VS Code, and quit Claude from its icon near the clock before you open it again.

## Ask for something

Say which file, and what you want. This went to Claude Code, word for word:

> Use Gyre on the photo dog.jpg in this folder: make it 1200 pixels wide at most, darken the corners softly like a vintage photo, warm the colours a little, put it on a dark background with round corners, and save it as WebP named "dog for the site". Then look at the result and tell me in two sentences what you did.

It asked Gyre what fits a photo, chose these steps and looked at the picture before it answered:

```
adjust warmth=8 colour=5 vignette=35 | round 6 | frame back=#0f172a pad=4 | resize 1200 max | to webp 90
```

![The photo of a puppy before, and after with dark corners, warm colours and a dark background](../news/agents-dog.webp)

More to try:

- *Turn all HEIC photos in this folder into JPG, at most 2000 pixels.*
- *Make film.mp4 smaller than 10 MB and cut out 0:12 to 0:20.*
- *Which of these PDFs is a scan? Make the text in it searchable.*
- *Write subtitles for talk.mp4 and translate them into French.*
- *From now on, turn every screenshot in this folder into WebP.*

## Add it by hand

**Copy the JSON** gives you this with the right path in it. Most apps take it as it is:

```
{
  "mcpServers": {
    "gyre": {
      "command": "C:\\Users\\you\\AppData\\Local\\Programs\\Gyre\\gyre.exe",
      "args": ["mcp"]
    }
  }
}
```

If the file already has `mcpServers`, put only the part named `gyre` inside it.

| App | Where it goes |
|---|---|
| Claude | `%APPDATA%\Claude\claude_desktop_config.json`. In the app: **Settings > Developer > Edit Config** |
| Cursor | `%USERPROFILE%\.cursor\mcp.json` |
| Antigravity | `%USERPROFILE%\.gemini\config\mcp_config.json`, for the app, the editor and the command line. In the editor: **MCP Servers > Manage MCP Servers > View raw config** |
| Gemini CLI | `%USERPROFILE%\.gemini\settings.json` |
| LM Studio | `%USERPROFILE%\.lmstudio\mcp.json`. In the app: **Program > Install > Edit mcp.json** |
| VS Code and Copilot | `%USERPROFILE%\.copilot\mcp-config.json`, with `"type": "stdio"` and `"tools": ["*"]` in the part named `gyre` |

Claude Code has a command of its own:

```powershell
claude mcp add --scope user gyre -- "$env:LOCALAPPDATA\Programs\Gyre\gyre.exe" mcp
```

Codex reads `%USERPROFILE%\.codex\config.toml`:

```toml
[mcp_servers.gyre]
command = 'C:\Users\you\AppData\Local\Programs\Gyre\gyre.exe'
args = ["mcp"]
```

Any other app that speaks MCP needs the same two things: the path of `gyre.exe`, and the word `mcp` after it. Gyre talks over standard input and output. Installed with the MSI, it is in `C:\Program Files\Gyre`.

## What they may do

![Settings, AI agents: what agents may do, and the list of what they did](../news/agents-did.webp)

- **Only make new ones** is how Gyre starts. An agent can make new files, but it can not replace, rename, move or shred yours.
- **Change and replace too** lets it work on your own files as well. What it replaces goes to the bin.
- **What they did** lists the last things, newest first. The list stays on this PC.
- The switch **AI agents may use Gyre** stops all of them at once.

The work itself happens on your PC, but what an agent reads or looks at goes to the company behind the AI, like anything else you give it. See [Privacy](privacy.md).

Check your AI app’s tool permissions before connecting it. Approval prompts vary by app.

## What they can use

| Tool | What it does |
|---|---|
| `what_can_gyre_do` | Lists what fits a file, with the steps |
| `run_steps` | Runs [steps](steps.md) on files. Interactive tools still need you |
| `convert_files` | Changes the format |
| `file_info`, `read_text`, `view_file` | Facts about a file, the text in it (also of scans and speech), and a picture of it |
| `download_media` | Saves a film or its sound from a link |
| `job` | Follows long work, or stops it |
| `open_in_gyre` | Opens the wheel, the editor or the timeline for you |
| `devices`, `send_to_device` | Sends files or text to a [linked device](devices.md) |
| `modules` | Lists and fetches [modules](modules.md) |
| `settings`, `skins` | Changes how Gyre works and looks, and can keep a skin that the AI wrote |
| `own_actions`, `watched_folders` | Puts steps on your wheel, or lets a folder work by itself |

## When it does not work

- **The AI does not know Gyre.** Start the app again. Then ask it: *What can Gyre do with a png?*
- **It worked before, and Gyre has moved.** Press **Add** once more, so the app learns the new place.
- **A module is missing.** Say yes when the agent asks to fetch it, or get it on the **Modules** page.
- **It answers that work takes long.** That is fine. It gets a number and asks Gyre again until the work is done.

This page was tried with Claude Code. The places for the other apps come from their own documentation. If one of them changed, please [tell us](https://github.com/1nf3rn0TV/gyre/issues).

## Take it away

Press **Remove** next to the app, or type `gyre mcp remove`. Uninstalling Gyre does it too.
