# Security Policy

## Supported Versions

Security fixes are provided for the latest minor release series on [GitHub Releases](https://github.com/1nf3rn0TV/gyre/releases).

| Version | Supported |
|---|---|
| `0.4.x` (latest) | :white_check_mark: |
| `< 0.4` | :x: |

Gyre includes automatic update checks (which you can manage or turn off in **Settings**). Please update to the latest release before reporting a security issue when possible.

---

## Reporting a Vulnerability

Please **do not** report security vulnerabilities through public GitHub issues or discussions.

Instead, report them privately using [GitHub Security Advisories](https://github.com/1nf3rn0TV/gyre/security/advisories/new) on this repository.

To help us reproduce and fix the issue quickly, please include:

- A clear description of the vulnerability and its potential impact
- Affected Gyre version (**Settings → About**) and Windows version
- Step-by-step reproduction instructions, proof-of-concept inputs, or relevant commands
- Any suggested fix or mitigation if you have one

### Areas of Particular Interest

- Unsafe parsing, command injection, or path traversal in file conversions, recipes, or external tool invocations (`gyre-engines`, `gyre-tools`, `gyre-formats`)
- Sandbox or validation bypasses in GLSL skin parsing and translation (`gyre-skin`)
- Permission bypasses or unintended file modification in the built-in MCP server (`gyre mcp`, see [AI agents](https://gyre.rip/docs/agents/))
- Vulnerabilities in device pairing, encrypted transfers (`gyre-devices`), the updater, or the optional sign-in worker (`server/`)

### Response Process

Gyre is maintained as an open-source project on a best-effort basis. We aim to acknowledge private reports promptly, investigate and confirm the impact, develop a fix, and coordinate disclosure once a patched release is available.

---

## Code Signing and Verifying Downloads

Every official Gyre release is built from this repository by GitHub Actions ([`.github/workflows/release.yml`](https://github.com/1nf3rn0TV/gyre/blob/main/.github/workflows/release.yml)) and published on GitHub Releases.

**Current code signing status:** Releases are **not signed yet**, so Windows SmartScreen may show a warning on first run. Gyre plans to apply for free open-source code signing through SignPath Foundation. Full details and reviewer/approver roles are documented in the [Code signing policy](https://gyre.rip/docs/signing/).

You can verify any download before running it:

1. **Compare SHA-256 checksums** against the `SHA256SUMS` file attached to each release:

   ```powershell
   Get-FileHash .\Gyre-Setup-x64.exe
   ```

2. **Verify GitHub build provenance attestation** using the [GitHub CLI](https://cli.github.com):

   ```powershell
   gh attestation verify .\Gyre-Setup-x64.exe --repo 1nf3rn0TV/gyre
   ```

For details on what runs offline versus optional online features (auto-updates, Workshop, media downloads, device transfers, and AI agents), see [Privacy](https://gyre.rip/docs/privacy/).
