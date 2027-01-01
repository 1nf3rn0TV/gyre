# Build from source

Gyre is written in Rust and uses Direct3D, Direct2D and DirectComposition. It only builds on Windows.

## What you need

- [Rust](https://rustup.rs) 1.91 or newer
- Visual Studio Build Tools with *Desktop development with C++*

## Build and run

```powershell
git clone https://github.com/1nf3rn0TV/gyre
cd gyre
cargo run
```

The first start takes a few seconds longer, because the skins are prepared for your graphics card.

## Release build

A release has the built-in skins already prepared inside, so it is built twice:

```powershell
cargo build -p gyre-app
Start-Process -Wait target/debug/gyre.exe "--bake", "crates/gyre-app/baked.bin"
cargo build --release -p gyre-app
python tools/licences.py
```

## Tests

```powershell
cargo test --workspace
```

The tests convert real files, so FFmpeg has to be installed.

## The website

The site needs [Node.js](https://nodejs.org) 22 or newer. Repeat the Rust build and copy the WebAssembly file whenever the skin checker or SVG tracer changes. Regenerate the site data when skins change.

```powershell
rustup target add wasm32-unknown-unknown
cargo run -p gyre-web --example site -- site/data
cargo build --profile web -p gyre-web --target wasm32-unknown-unknown
Copy-Item target/wasm32-unknown-unknown/web/gyre_web.wasm site/data/checker.wasm
cd site
npm ci
npm run dev
```

It is then on `http://localhost:4190` and builds again whenever you save a file.

## How it is put together

| Folder | What is in it |
|---|---|
| `crates/gyre-app` | The app: the wheel's window, the studio, drag and drop, the tray |
| `crates/gyre-wheel` | How the wheel moves and which slice you point at |
| `crates/gyre-skin` | Reading, checking and translating skins, and the AI prompt |
| `crates/gyre-engines` | Conversion engines and tool detection |
| `crates/gyre-tools` | Recipes, modules, file tools and conversions |
| `crates/gyre-devices` | Device pairing and direct transfers |
| `server` | Cloudflare Worker for optional email sign-in |
| `tools/policy` | Group Policy templates |
| `workshop` | Community skins and slices |
| `crates/gyre-formats` | What every format can become |
| `crates/gyre-web` | Skins for the website, in WebGL |
| `skins` | The built-in skins |
| `site` | This website |

A skin is GLSL. [naga](https://github.com/gfx-rs/wgpu/tree/trunk/naga) checks it and translates it to HLSL for the app and to WebGL for the website, so both draw the same wheel.

## The package for the Microsoft Store

```
cargo build --release -p gyre-app
cargo build --release -p gyre-menu
python tools/store.py built out
```

`built` holds `x64/` and `arm64/`, each with `gyre.exe` and `gyre_menu.dll`. One of them is enough to try it. Every release build on GitHub makes the package too and keeps it as the file `store` of that run.

In a package, Windows brings new versions, starts Gyre with the PC and asks `gyre-menu` for the entry in the right click menu. [`package.rs`](https://github.com/1nf3rn0TV/gyre/blob/main/crates/gyre-app/src/package.rs) holds everything that is different there. To try it on a PC in developer mode, run `Add-AppxPackage -Register out/x64/AppxManifest.xml` in PowerShell.
