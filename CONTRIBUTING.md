# Contributing to Gyre

Thanks for your interest in contributing to Gyre! Whether you are reporting a bug, proposing a feature, publishing a shader skin or custom slice, improving documentation, or writing Rust code, every contribution helps.

Please read our [Code of Conduct](CODE_OF_CONDUCT.md) before participating. For security vulnerabilities, do **not** open a public issue—follow [SECURITY.md](SECURITY.md) instead.

---

## Reporting Bugs and Suggesting Ideas

Before opening a new issue, check [Problems and fixes](https://gyre.rip/docs/problems/) and search [existing issues](https://github.com/1nf3rn0TV/gyre/issues) to see if it has already been reported.

Use the matching issue form in [`.github/ISSUE_TEMPLATE/`](.github/ISSUE_TEMPLATE/) via [New Issue](https://github.com/1nf3rn0TV/gyre/issues/new/choose):

- **Something does not work** (`problem.yml`) — Bug reports. Include your Gyre version (**Settings → About**), Windows version, GPU, and `problems.txt` if relevant (review the log first to make sure it does not contain private file names).
- **An idea** (`idea.yml`) — Feature requests. Describe the input file, expected output, and when you would use it.
- **Publish a skin** (`skin.yml`) — Submit a GLSL skin to the community Workshop.
- **Share a slice** (`slice.yml`) — Submit a custom recipe/slice for the community list.

For open-ended questions or design discussions, feel free to use [GitHub Discussions](https://github.com/1nf3rn0TV/gyre/discussions).

---

## Contributing Skins and Slices

You do not need Rust or a pull request to share skins or slices with everyone:

- **Skins:** A Gyre skin is a single text file with TOML metadata (`[skin]`, `[wheel]`, `[page]`, `[vars]`) and a GLSL 4.50 shader (`wheel.glsl`), validated and translated by `naga`. Read [Making a Gyre skin](https://gyre.rip/docs/make-a-skin/) and [Share a skin](https://gyre.rip/docs/share/). To publish, open **Workshop → Publish a skin** in Gyre (or use the **Publish a skin** issue form). Make sure `author`, `about`, and `license` (such as `CC0-1.0`) are filled in. The Workshop bot validates the shader and renders a preview automatically before maintainer review.
- **Slices:** Open **Wheel → Your own**, pick a slice, and choose **Share** (or use the **Share a slice** issue form). The Workshop bot checks the pipeline steps automatically.

---

## Building Gyre from Source

Gyre is written in Rust and uses Direct3D 11, Direct2D, and DirectComposition, so the desktop app only builds and runs on **Windows** (64-bit Windows 10 version 1903 or later).

### Prerequisites

- [Rust](https://rustup.rs) **1.91 or newer**
- **Visual Studio Build Tools** with the *Desktop development with C++* workload
- **FFmpeg** on your `PATH` (required to run the full test suite, which converts real files)

### Build and Run

```powershell
git clone https://github.com/1nf3rn0TV/gyre
cd gyre
cargo run
```

The first launch takes a few extra seconds while the built-in skins are compiled for your GPU. For release builds (baking skins with `--bake`) and Microsoft Store packaging, see [Build from source](https://gyre.rip/docs/build/) ([`docs/build.md`](docs/build.md)).

### Running Tests

```powershell
cargo test --workspace
```

CI runs `cargo test --workspace --locked --no-fail-fast` on `windows-latest` with FFmpeg installed, and also runs `cargo test --locked -p gyre-engines` without ImageMagick on `PATH` to verify built-in fallbacks.

### Repository Layout

| Path | Purpose |
|---|---|
| `crates/gyre-app` | Desktop app: radial wheel window, Studio, drag-and-drop, tray, MCP entrypoint |
| `crates/gyre-wheel` | Wheel physics, animation, and slice hit-testing |
| `crates/gyre-skin` | Parsing, validating, and translating GLSL skins via `naga` |
| `crates/gyre-formats` | Format registry and conversion graphs |
| `crates/gyre-engines` | Conversion backends and external tool detection |
| `crates/gyre-tools` | File tools, recipes, modules, and conversion pipelines |
| `crates/gyre-devices` | Device pairing and encrypted transfers |
| `crates/gyre-menu` | Windows shell context menu (`Open in Gyre`) |
| `crates/gyre-web` | WebGL skin translator and WASM skin checker for the website |
| `skins/` | Built-in offline skins |
| `workshop/` | Community Workshop skins and slices |
| `docs/` | Documentation Markdown sources |
| `site/` | Static website (`https://gyre.rip/`, requires Node.js 22+) |
| `server/` | Cloudflare Worker for optional email sign-in |

### Documentation and Website

The website lives in `site/` and uses content from `docs/`. It requires [Node.js](https://nodejs.org) **22 or newer**. See the **The website** section in [`docs/build.md`](docs/build.md) for local preview (`npm ci` and `npm run dev` on `http://localhost:4190`) and regenerating WebGL skin data when shaders change.

---

## Pull Request Guidelines

1. **Discuss big changes first.** For new features, architectural changes, or new crates/dependencies, open an issue or discussion before investing heavily in code.
2. **Keep pull requests focused.** One fix or feature per PR makes review fast and clean.
3. **Match the codebase style.** Run `cargo fmt` and keep error handling, UI copy, and docs clear and concise.
4. **Verify before opening.** Run `cargo test --workspace` on Windows (and `npm run build` inside `site/` if you edited docs or site files). Include how you tested—especially Windows version and GPU for rendering or skin changes.
5. **Preserve generated sections.** Do not manually hand-edit auto-generated blocks such as the credits section in `README.md` (generated from `docs/credits.md` via `tools/readme.py`).

---

## Licensing

By contributing code or documentation to Gyre, you agree that your contributions will be licensed under the [Apache License 2.0](LICENSE). Third-party attributions are tracked in [NOTICE.md](NOTICE.md). Community skins submitted to `workshop/` carry the license declared in their `[skin]` metadata.
