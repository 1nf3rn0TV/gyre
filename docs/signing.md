# Code signing

This page says who makes the releases, how they are built, and how you can check a download.

## Where releases come from

Every release is built by GitHub Actions from the public source code, never on someone's own PC. The build is described in [`.github/workflows/release.yml`](https://github.com/1nf3rn0TV/gyre/blob/main/.github/workflows/release.yml).

## Check a download

Each release has a file called `SHA256SUMS`. Compare it with your download:

```powershell
Get-FileHash .\gyre-windows-x64.zip
```

With the [GitHub CLI](https://cli.github.com) you can also prove that GitHub built it from this repository:

```powershell
gh attestation verify .\gyre-windows-x64.zip --repo 1nf3rn0TV/gyre
```

## Code signing policy

Releases are not signed yet. The project will apply to SignPath Foundation, which signs open source programs for free. It only accepts projects that already have a release.

Once it is approved: free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org). Every release then waits for a person to approve it before it is signed.

- **Committers and reviewers:** [1nf3rn0TV](https://github.com/1nf3rn0TV)
- **Approvers:** [1nf3rn0TV](https://github.com/1nf3rn0TV)

Privacy: this program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. The [privacy page](privacy.md) has the details.
