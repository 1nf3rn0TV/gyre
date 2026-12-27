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

<a href="https://github.com/1nf3rn0TV/gyre/releases/latest"><img src="docs/images/readme/key-download.svg" alt="Download"></a>
<a href="https://1nf3rn0tv.github.io/gyre/"><img src="docs/images/readme/key-website.svg" alt="Website"></a>
<a href="https://1nf3rn0tv.github.io/gyre/docs/"><img src="docs/images/readme/key-docs.svg" alt="Docs"></a>
<a href="https://1nf3rn0tv.github.io/gyre/skins/"><img src="docs/images/readme/key-skins.svg" alt="Skins"></a>
<a href="#credits"><img src="docs/images/readme/key-credits.svg" alt="Credits"></a>

<br>

Gyre is a small, free app for Windows. While you drag a file, press a key and a wheel opens under your pointer.<br>
Let go on a slice and the file is converted, shrunk, moved or copied right there.

<br>

<img src="docs/images/gyre.webp" width="1000" alt="Recording of Gyre: a photo is dragged, Shift is pressed, the wheel opens, and the photo is dropped on WebP">

<br><br>
<img src="docs/images/readme/line.svg" width="1000" alt="">

<h3>Three keys, three wheels</h3>

<table>
  <tr>
    <td align="center" width="33%"><img src="docs/images/readme/three-shift.svg" width="270" alt="Shift"></td>
    <td align="center" width="33%"><img src="docs/images/readme/three-ctrl.svg" width="270" alt="Ctrl"></td>
    <td align="center" width="33%"><img src="docs/images/readme/three-alt.svg" width="270" alt="Alt"></td>
  </tr>
  <tr>
    <td align="center" valign="top"><strong>Convert</strong><br>Pictures, video and sound, in the formats that fit the file.</td>
    <td align="center" valign="top"><strong>Tools</strong><br>Compress, rotate, mirror, mute, read text and more.</td>
    <td align="center" valign="top"><strong>Actions</strong><br>Copy, move, zip, copy the path or open a terminal.</td>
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
| A picture | JPG, PNG, WebP, AVIF, PDF, GIF, ICO, TIFF, BMP |
| A video | MP4, WebM, GIF, MP3, MOV, MKV, WAV, AVI, M4A |
| Sound | MP3, WAV, FLAC, M4A, OGG, Opus, AAC, AIFF |

| Ctrl | Works on | What you get |
|---|---|---|
| Compress | JPG, PNG, WebP, video, sound | A smaller file |
| Under 10 MB | Video | Small enough for most chats and mail |
| Half size | Pictures, GIF, video | Half the width and height |
| Rotate | Pictures, video | Turn left, right or halfway around |
| Mirror | Pictures | Left and right swapped |
| Square | Pictures | Cut to a square from the middle |
| Strip info | JPG, PNG, video, sound | No location, camera or other hidden details |
| One PDF | Several pictures | One PDF with a page for each |
| Read text | Pictures | The text in the picture, on your clipboard |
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

The wheel shows up to eight slices that fit your file. [Formats and tools](https://1nf3rn0tv.github.io/gyre/docs/formats/) has the rest.

</details>

<p align="right"><a href="#top">Back to top</a></p>

<div align="center">
<img src="docs/images/readme/line.svg" width="1000" alt="">

<h3>Get it</h3>
</div>

Choose the x64 or ARM64 files on the [release page](https://github.com/1nf3rn0TV/gyre/releases). Setup lets you choose modules. For a portable copy, unpack the zip and start `gyre.exe`. The MSI installs for everyone.

This guide covers 0.2.0. If GitHub still lists 0.1.0, the website preview is a separate unsigned x64 build. [Check your download](docs/signing.md). Gyre needs 64-bit Windows 10 version 1903 or later and Direct3D 11.

### Try it

- Resize a photo, add a frame or join PDFs. Save a [recipe](docs/recipes.md) and use it in a [watched folder](docs/watched-folders.md).
- Add [modules](docs/modules.md) for smooth motion, speech and translation. Paste a media link into [Downloads](docs/downloads.md).
- Connect [another PC or a phone](docs/devices.md). Use the [keyboard](docs/keyboard.md) or switch [languages](docs/languages.md).

<p align="right"><a href="#top">Back to top</a></p>

<div align="center">
<img src="docs/images/readme/line.svg" width="1000" alt="">

<h3>Make it yours</h3>

Gyre comes with 55 skins, each a real shader. Change the colours, font, size and speed in the studio,<br>
or [try them in your browser](https://1nf3rn0tv.github.io/gyre/skins/) first.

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

- [Change a skin](https://1nf3rn0tv.github.io/gyre/docs/change-a-skin/)
- [Let an AI write a skin](https://1nf3rn0tv.github.io/gyre/docs/ai/)
- [Making a Gyre skin](https://1nf3rn0tv.github.io/gyre/docs/make-a-skin/), the full manual
- [Share skins](https://1nf3rn0tv.github.io/gyre/docs/share/) in the free workshop.

<p align="right"><a href="#top">Back to top</a></p>

<div align="center">
<img src="docs/images/readme/line.svg" width="1000" alt="">

<h3>Your files stay yours</h3>

<table>
  <tr><td><strong>Saving</strong></td><td>Conversions normally make a copy. Watched folders can also move or replace originals.</td></tr>
  <tr><td><strong>Local conversion</strong></td><td>No account needed to convert. See <a href="docs/privacy.md">what goes online</a> for updates, downloads and sharing.</td></tr>
  <tr><td><strong>Long jobs step aside</strong></td><td>They move to a card in the corner with a Cancel button, so you can keep working.</td></tr>
  <tr><td><strong>Right click too</strong></td><td>Turn on <em>Open in Gyre</em> in Settings and the wheel opens without dragging.</td></tr>
  <tr><td><strong>Ready when you are</strong></td><td>Gyre can start with Windows. This is off until you turn it on.</td></tr>
</table>

</div>

<p align="right"><a href="#top">Back to top</a></p>

<div align="center">
<img src="docs/images/readme/line.svg" width="1000" alt="">

<h3>Build it</h3>
</div>

You need [Rust](https://rustup.rs) 1.91 or newer and the Visual Studio Build Tools with *Desktop development with C++*.

```powershell
git clone https://github.com/1nf3rn0TV/gyre
cd gyre
cargo run
```

[Build from source](https://1nf3rn0tv.github.io/gyre/docs/build/) covers release builds, tests and what is in each folder. Ideas and bugs are welcome in [Issues](https://github.com/1nf3rn0TV/gyre/issues).

<p align="right"><a href="#top">Back to top</a></p>

<div align="center">
<img src="docs/images/readme/line.svg" width="1000" alt="">

<h3>Credits</h3>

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

<h3>Licence</h3>

Gyre is free and open source under [Apache-2.0](LICENSE). Code from other projects keeps its own licence, see [NOTICE.md](NOTICE.md).

[Code signing policy](https://1nf3rn0tv.github.io/gyre/docs/signing/) &nbsp;&nbsp; [Privacy](https://1nf3rn0tv.github.io/gyre/docs/privacy/) &nbsp;&nbsp; [Uninstall](https://1nf3rn0tv.github.io/gyre/docs/uninstall/)

</div>
