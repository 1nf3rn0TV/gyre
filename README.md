<a id="top"></a>

<div align="center">

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/wheel-dark.svg">
    <img src="docs/images/readme/wheel-light.svg" width="1000" alt="A photo is dragged onto a wheel of formats and comes out as a WebP">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/name-dark.svg">
    <img src="docs/images/readme/name-light.svg" width="1000" alt="Gyre. Drop a file on the wheel.">
  </picture>
</p>

<h1>Offline File Converter, Media Toolbox &amp; Shader Radial Menu for Windows</h1>

<a href="https://github.com/1nf3rn0TV/gyre/releases/latest"><img src="docs/images/readme/key-download.svg" alt="Download"></a>
<a href="https://gyre.rip/"><img src="docs/images/readme/key-website.svg" alt="Website"></a>
<a href="https://gyre.rip/docs/"><img src="docs/images/readme/key-docs.svg" alt="Docs"></a>
<a href="https://gyre.rip/skins/"><img src="docs/images/readme/key-skins.svg" alt="Skins"></a>
<a href="#credits"><img src="docs/images/readme/key-credits.svg" alt="Credits"></a>

<br>

Gyre is a free, open-source **offline file converter** and **radial menu** for Windows 10 and Windows 11.<br>
Drag any file, press a key, and a wheel opens under your pointer — convert **WebP, AVIF, PNG, JPG, GIF, PDF** (and read **HEIC**), **MP4, WebM, MKV**, **MP3, FLAC, WAV**, compress videos under 10 MB for Discord, run **OCR**, or strip **EXIF metadata**, **100% local and offline**.

<br>

<img src="docs/images/gyre.webp" width="1000" alt="Recording of Gyre: a photo is dragged, Shift is pressed, the wheel opens, and the photo is dropped on WebP">

<br><br>
<img src="docs/images/readme/line.svg" width="1000" alt="">

<h2>Three keys, three wheels — Convert, Tools &amp; Actions</h2>

<table>
  <tr>
    <td align="center" width="33%"><img src="docs/images/readme/three-shift.svg" width="270" alt="Shift — Convert files"></td>
    <td align="center" width="33%"><img src="docs/images/readme/three-ctrl.svg" width="270" alt="Ctrl — Media and file tools"></td>
    <td align="center" width="33%"><img src="docs/images/readme/three-alt.svg" width="270" alt="Alt — File actions"></td>
  </tr>
  <tr>
    <td align="center" valign="top"><strong>Convert</strong><br>Images (<strong>WebP, AVIF, PNG, JPG, GIF, PDF</strong>; reads <strong>HEIC</strong> &amp; JPEG XL), video (<strong>MP4, WebM, MKV</strong>) and audio (<strong>MP3, FLAC, WAV</strong>) via native engines &amp; <strong>FFmpeg</strong>.</td>
    <td align="center" valign="top"><strong>Tools</strong><br>Compress (including <strong>Under 10 MB</strong> for Discord &amp; chat), resize, rotate, mirror, mute, <strong>Read text (OCR)</strong>, <strong>Strip info (EXIF &amp; metadata)</strong>, join PDFs and more.</td>
    <td align="center" valign="top"><strong>Actions</strong><br>Copy, move (with Explorer Ctrl+Z undo), zip, copy the full path or open a terminal in that folder.</td>
  </tr>
</table>

Turn the scroll wheel to go to the next wheel. Esc closes it.<br>
Drag many files at once and Gyre shows what works for all of them.

</div>

<br>

<details>
<summary><strong>Examples from the wheel</strong></summary>
<br>

| You drag | Shift turns it into |
|---|---|
| A picture *(PNG, JPG, WebP, HEIC, AVIF & more)* | JPG, PNG, WebP, AVIF, PDF, GIF, ICO, TIFF, BMP, SVG |
| A video *(MP4, MOV, MKV, WebM, AVI & more)* | MP4, WebM, GIF, MP3, MOV, MKV, WAV, AVI, M4A |
| Sound *(MP3, WAV, FLAC, M4A, OGG & more)* | MP3, WAV, FLAC, M4A, OGG, Opus, AAC, AIFF |

Open **SVG → Vectorize** on a picture to compare the original with editable paths. Use **Logo** for flat colours, **Illustration** for a richer palette, **Photo** for shading or **Single strokes** for ink on light paper. Drag the divider to compare the original with the trace. The preview uses up to 800 pixels on the long side. Export up to 2,000 pixels by default or choose **4K** for up to 4,096. **AI cleanup** runs the optional Real-ESRGAN drawing model locally before tracing a logo.

Try **Compress → JPEG preview** to inspect the image at different quality levels. **Frame → Screenshot** adds a window frame and a gradient. **Background → Sticker options** lets you choose an outline colour and width. For local retouching, open **Edit → Repair** and paint over an object. [See the recipes](docs/recipes.md) for examples.

| Ctrl | Works on | What you get |
|---|---|---|
| Compress | JPG, PNG, WebP, video, sound | A smaller file |
| Under 10 MB | Video | Small enough for Discord, chats and email |
| Half size | Pictures, GIF, video | Half the width and height |
| Rotate | Pictures, video | Turn left, right or halfway around |
| Mirror | Pictures | Left and right swapped |
| Square | Pictures | Cut to a square from the middle |
| Strip info *(EXIF & metadata)* | JPG, PNG, video, sound | Removes location, camera and other hidden details |
| One PDF | Several pictures | One PDF with a page for each |
| Read text *(OCR)* | Pictures | Built-in Windows OCR — copies text from the picture to your clipboard |
| Mute | Video | No sound |
| 2x faster | GIF, video, sound | Double speed |
| Take frame | GIF, video | One picture from it, as PNG |
| Even volume | Sound | The same loudness from start to end |
| Cut silence | Sound | No silence at the start and end |
| Mono | Sound | One channel in place of two |

| Alt | What it does |
|---|---|
| Copy path | Puts the full path on the clipboard |
| Copy | Puts the file on the clipboard |
| Copy to, Move to | Asks for a folder. Ctrl+Z in Explorer undoes it |
| Zip | Makes one zip beside the files |
| Terminal | Opens a terminal in that folder |

The wheel shows up to eight slices that fit your file. [Formats and tools](https://gyre.rip/docs/formats/) and [Every slice](https://gyre.rip/docs/slices/) cover documents, PDFs, archives, fonts, subtitles and more.

</details>

<p align="right"><a href="#top">Back to top</a></p>

<div align="center">
<img src="docs/images/readme/line.svg" width="1000" alt="">

<h2>Why Gyre?</h2>

<table>
  <tr><td><strong>Native Rust + Direct3D 11</strong></td><td>Written in Rust on Win32, Direct3D 11 and Direct2D — no Electron, no browser engine overhead, instant startup and smooth GPU-rendered wheels.</td></tr>
  <tr><td><strong>100% offline &amp; local conversion</strong></td><td>Convert images, video, audio and PDFs directly on your PC with zero cloud uploads, no file-size paywalls and no account required.</td></tr>
  <tr><td><strong>Instant radial wheel under your cursor</strong></td><td>Press Shift, Ctrl or Alt mid-drag instead of waiting on slow, nested Windows 11 context menus (or enable <em>Open in Gyre</em> for right-click).</td></tr>
  <tr><td><strong>Optional local modules</strong></td><td>Keep the base install tiny and add <strong>FFmpeg</strong>, <strong>yt-dlp</strong>, <strong>Whisper</strong>, <strong>Real-ESRGAN</strong>, <strong>RIFE</strong> and local translation only when you want them.</td></tr>
  <tr><td><strong>160 GLSL shader skins</strong></td><td>Real GPU shaders you can customise live in the studio, browse in the Workshop, or generate with a built-in AI prompt.</td></tr>
  <tr><td><strong>Built-in MCP server for AI agents</strong></td><td>Connect Claude, Cursor, Codex, Antigravity, Gemini CLI or VS Code with <code>gyre mcp add</code> so agents can inspect, convert, OCR and automate local files safely.</td></tr>
</table>

</div>

<p align="right"><a href="#top">Back to top</a></p>

<div align="center">
<img src="docs/images/readme/line.svg" width="1000" alt="">

<h2>Download for Windows</h2>
</div>

<div align="center">

<img src="docs/images/setup.webp" width="760" alt="Recording of the setup: a module is ticked, Gyre installs, and the slices of the wheel light up one after the other until it is ready">

| Download | For |
|---|---|
| **[Gyre-Setup-x64.exe](https://github.com/1nf3rn0TV/gyre/releases/latest/download/Gyre-Setup-x64.exe)** | The installer, for almost every PC. No admin rights needed. |
| [Gyre-Setup-arm64.exe](https://github.com/1nf3rn0TV/gyre/releases/latest/download/Gyre-Setup-arm64.exe) | Windows on ARM, such as Snapdragon laptops. |
| [Gyre-x64.msi](https://github.com/1nf3rn0TV/gyre/releases/latest/download/Gyre-x64.msi) or [Gyre-arm64.msi](https://github.com/1nf3rn0TV/gyre/releases/latest/download/Gyre-arm64.msi) | Everyone who uses a PC, in Program Files. |
| [gyre-windows-x64.zip](https://github.com/1nf3rn0TV/gyre/releases/latest/download/gyre-windows-x64.zip) or [gyre-windows-arm64.zip](https://github.com/1nf3rn0TV/gyre/releases/latest/download/gyre-windows-arm64.zip) | Portable ZIP — nothing to install: unpack and start `gyre.exe`. |

</div>

Gyre needs 64-bit Windows 10 (version 1903 or later) or Windows 11 and Direct3D 11. It updates itself, and you can turn that off.

Releases are not signed yet, so Windows may show a blue "Windows protected your PC" window. [Check your download](https://gyre.rip/docs/signing/), then choose *More info* and *Run anyway*.

[First steps](https://gyre.rip/docs/) &nbsp;&nbsp; [What is new](https://gyre.rip/news/) &nbsp;&nbsp; [All releases](https://github.com/1nf3rn0TV/gyre/releases) &nbsp;&nbsp; [Problems and fixes](https://gyre.rip/docs/problems/)

### Modules, recipes & workflows

- **Recipes & watched folders:** Resize a photo, add a frame, strip EXIF metadata or join PDFs. Save multi-step workflows as a [recipe](https://gyre.rip/docs/recipes/) and automate any directory with a [watched folder](https://gyre.rip/docs/watched-folders/).
- **Optional local modules:** Install [modules](https://gyre.rip/docs/modules/) on demand — **FFmpeg** (video, audio, AVIF/HEIC/JPEG XL), **yt-dlp** (paste media links into [Downloads](https://gyre.rip/docs/downloads/)), **Whisper** (local speech-to-text & subtitles), **Real-ESRGAN** (image & video upscaling), **RIFE** (60/120 fps motion interpolation) and local translation.
- **Devices, keyboard & languages:** Sign in with your mail to link [another PC or send files to a phone](https://gyre.rip/docs/devices/). Drive the wheel from the [keyboard](https://gyre.rip/docs/keyboard/) or switch [languages](https://gyre.rip/docs/languages/).

### Built-in MCP server for AI agents

Gyre includes a local stdio **MCP server** so **Claude**, **Claude Code**, **Codex**, **Cursor**, **Antigravity**, **Gemini CLI**, **VS Code / Copilot** and **LM Studio** can inspect, convert, compress, OCR and automate files on your PC.

Connect all detected AI apps in **Settings → AI agents** with one click, or turn on **In every console** in **Settings → General** and run:

```powershell
gyre mcp add
```

Use `gyre mcp list` and `gyre mcp add <app>` to connect a single client, or `gyre mcp remove` to disconnect. Agents start in **Only make new ones** mode (your originals stay untouched unless you opt in), every action is recorded in a local log, and a single switch pauses all agent access. See [Let an AI agent use Gyre](https://gyre.rip/docs/agents/) and [every step](https://gyre.rip/docs/steps/) an agent can combine.

<p align="right"><a href="#top">Back to top</a></p>

<div align="center">
<img src="docs/images/readme/line.svg" width="1000" alt="">

<h2>Make it yours — 160 GLSL Shader Skins</h2>

Gyre comes with [160 skins](https://gyre.rip/skins/) you can use offline. Change the colours, font, size and speed in the studio.<br>
Try [Lunar Phase Medallion](https://gyre.rip/skins/#lunar-phase-medallion), [Diamond Ring Eclipse](https://gyre.rip/skins/#diamond-ring-eclipse) or [Aizome Shibori Linen](https://gyre.rip/skins/#aizome-shibori-linen) in your browser.

<br>

<img src="docs/images/skins.webp" width="900" alt="The same wheel in seven of the skins, one after another">

<br><br>

<img src="docs/images/studio.webp" width="760" alt="The studio: stepping through the skins with the arrows, picking one from all of them, and changing the accent colour">

</div>

<br>

A skin is one text file: its settings on top, a GLSL function below. Every setting you add becomes a slider, a colour or a font picker in the studio.

```toml
[skin]
name = "Soft ring"
author = "Your name"

[vars]
accent = { kind = "color", label = "Accent", value = "#ff1626" }
gap = { kind = "number", label = "Gap", value = 0.04, min = 0.0, max = 0.12 }
```

**No code needed.** Press **Copy AI prompt**, paste it into any AI chat and say what you want. The prompt holds the whole skin manual, and Gyre checks the answer before it runs.

- [Change a skin](https://gyre.rip/docs/change-a-skin/)
- [Let an AI write a skin](https://gyre.rip/docs/ai/)
- [Making a Gyre skin](https://gyre.rip/docs/make-a-skin/), the full manual
- [Browse the Workshop](https://gyre.rip/workshop/) by name, author or style. Select **Hide bundled skins** to find designs beyond the 160 included with Gyre.
- [Share a skin](https://gyre.rip/docs/share/) with a friend or publish it in the Workshop.

<p align="right"><a href="#top">Back to top</a></p>

<div align="center">
<img src="docs/images/readme/line.svg" width="1000" alt="">

<h2>Your files stay yours — 100% Local &amp; Private</h2>

<table>
  <tr><td><strong>Saving</strong></td><td>Conversions normally make a copy. Watched folders can also move or replace originals.</td></tr>
  <tr><td><strong>Local conversion</strong></td><td>No uploads and no account needed to convert, run OCR or strip EXIF metadata. See <a href="https://gyre.rip/docs/privacy/">what goes online</a> for optional updates, downloads and sharing.</td></tr>
  <tr><td><strong>Long jobs step aside</strong></td><td>They move to a card in the corner with a Cancel button, so you can keep working.</td></tr>
  <tr><td><strong>Right click too</strong></td><td>Turn on <em>Open in Gyre</em> in Settings and the wheel opens without dragging.</td></tr>
  <tr><td><strong>Ready when you are</strong></td><td>Gyre can start with Windows. This is off until you turn it on.</td></tr>
</table>

</div>

<p align="right"><a href="#top">Back to top</a></p>

<div align="center">
<img src="docs/images/readme/line.svg" width="1000" alt="">

<h2>Build from source (Rust)</h2>
</div>

You need [Rust](https://rustup.rs) 1.91 or newer and the Visual Studio Build Tools with *Desktop development with C++*.

```powershell
git clone https://github.com/1nf3rn0TV/gyre
cd gyre
cargo run
```

[Build from source](https://gyre.rip/docs/build/) covers release builds, tests and what is in each folder. Contributions are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md), report bugs in [Issues](https://github.com/1nf3rn0TV/gyre/issues), or report security concerns via [SECURITY.md](SECURITY.md).

<p align="right"><a href="#top">Back to top</a></p>

<div align="center">
<img src="docs/images/readme/line.svg" width="1000" alt="">

<h2>Credits</h2>

Gyre stands on the work of many people who gave theirs away for free.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/credits-dark.svg">
  <img src="docs/images/readme/credits-light.svg" width="1000" alt="The names below, rolling by like the end of a film">
</picture>

<!-- credits: written by tools/readme.py from docs/credits.md -->

<h4>Code inside Gyre</h4>

| Project | By | What Gyre uses | Licence |
|---|---|---|---|
| [Clementine](https://github.com/TejasLamba2006/clementine) | Tejas Lamba | Noticing a drag and receiving the dropped files | MIT |
| Flux | the author of Gyre | Reading, checking and converting files | MIT |

The full licence text is in [`NOTICE.md`](https://github.com/1nf3rn0TV/gyre/blob/main/NOTICE.md).

<h4>Apps that showed the way</h4>

Gyre was planned after studying these projects. None of their code is inside, but each one had an idea worth learning from. Go and try them too.

| Project | By |
|---|---|
| [Vertex](https://github.com/w0otdev/Vertex) | w0otdev |
| [DragWheel](https://github.com/ilukezippo/DragWheel) | ilukezippo |
| [Filee](https://github.com/KnifeLemon/Filee) | Myeonggu Kim |
| [file_action](https://github.com/Metamorfolog/file_action) | Metamorfolog |
| [DragConvert](https://github.com/j4yop/DragConvert) | j4yop |
| [Swivel](https://github.com/jonathanlotan/Swivel) | Jonathan Lotan |
| [dropwheel](https://github.com/mettignis/dropwheel) | mettignis |

<h4>Building blocks of the app</h4>

| Project | What it does here | Licence |
|---|---|---|
| [Rust](https://www.rust-lang.org) | The language Gyre is written in | MIT or Apache-2.0 |
| [windows-rs](https://github.com/microsoft/windows-rs) | Talks to Windows, Direct3D and Direct2D | MIT or Apache-2.0 |
| [naga](https://github.com/gfx-rs/wgpu/tree/trunk/naga) | Checks and translates every skin | MIT or Apache-2.0 |
| [image](https://github.com/image-rs/image) | Reads and writes pictures | MIT or Apache-2.0 |
| [toml](https://github.com/toml-rs/toml) and [serde](https://github.com/serde-rs/serde) | Settings and skin files | MIT or Apache-2.0 |
| [zip](https://github.com/zip-rs/zip2) | Makes zip files | MIT |
| [anyhow](https://github.com/dtolnay/anyhow) and [thiserror](https://github.com/dtolnay/thiserror) | Clear error messages | MIT or Apache-2.0 |
| [parking_lot](https://github.com/Amanieu/parking_lot) | Work in the background | MIT or Apache-2.0 |
| [winresource](https://github.com/BenjaminRi/winresource) | The icon and details of the exe | MIT |

Those bring smaller packages with them. Every release has a file called `LICENCES.txt` that names all of them with their licence texts.

<h4>Accessibility, devices and modules</h4>

| Project | What it does here |
|---|---|
| [AccessKit](https://accesskit.dev/) | Windows UI Automation |
| [iroh](https://www.iroh.computer/) | Device connections |
| [FFmpeg](https://ffmpeg.org) | Video and sound |
| [yt-dlp](https://github.com/yt-dlp/yt-dlp) and [Deno](https://deno.com/) | Reading media links |
| [cloudflared](https://github.com/cloudflare/cloudflared) | Temporary phone tunnels |
| [RIFE](https://github.com/hzwer/ECCV2022-RIFE) | Motion interpolation |
| [Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN) | Upscaling |
| [Whisper](https://github.com/openai/whisper) | Speech recognition |
| [Tencent Hunyuan](https://huggingface.co/tencent) | Local translation |

Optional programs and models download separately under their own terms. The download queue also draws on ideas from cobalt and Stacher. Blip inspired the Devices page.

<h4>This website</h4>

| Project | What it does here | Licence |
|---|---|---|
| [Tabler Icons](https://github.com/tabler/tabler-icons) | Every icon | MIT |
| [Lenis](https://github.com/darkroomengineering/lenis) | Smooth scrolling | MIT |
| [Shiki](https://github.com/shikijs/shiki) | Colours in code | MIT |
| [Marked](https://github.com/markedjs/marked) | Turns these texts into pages | MIT |
| [esbuild](https://github.com/evanw/esbuild) | Packs the scripts | MIT |
| [Unbounded](https://github.com/w3f/unbounded) | The headline font | OFL-1.1 |
| [Outfit](https://github.com/Outfitio/Outfit-Fonts) | The reading font | OFL-1.1 |
| [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) | The code font | OFL-1.1 |
| [Fontsource](https://github.com/fontsource/fontsource) | Font files, ready to host | MIT |

The red keys follow the "learn more" button by Madflows on [Uiverse](https://uiverse.io).

<!-- /credits -->

</div>

<p align="right"><a href="#top">Back to top</a></p>

<div align="center">
<img src="docs/images/readme/line.svg" width="1000" alt="">

<h2>Licence</h2>

Gyre is free and open source under [Apache-2.0](LICENSE). Code from other projects keeps its own licence — see [NOTICE.md](NOTICE.md).

[Contributing](CONTRIBUTING.md) &nbsp;&nbsp; [Security](SECURITY.md) &nbsp;&nbsp; [Code signing policy](https://gyre.rip/docs/signing/) &nbsp;&nbsp; [Privacy](https://gyre.rip/docs/privacy/) &nbsp;&nbsp; [Uninstall](https://gyre.rip/docs/uninstall/)

<br>

If Gyre saves you time, consider starring the repository, sharing a custom skin in the [Workshop](https://gyre.rip/workshop/), or saying hi in [Discussions](https://github.com/1nf3rn0TV/gyre/discussions).

</div>
