# Signing and releases

This page explains how UMI builds its downloadable files in GitHub Actions and how optional Windows code signing fits in. It names settings only. It never holds a key, a certificate, or a password.

The workflow file is `.github/workflows/release.yml`.

## The three triggers

1. **A version tag.** Push a tag such as `v0.1.1`. The workflow builds the Windows installer and exe and the Linux AppImage and zip, then creates or updates a GitHub Release for that tag and attaches the files.
2. **A manual run.** Open Actions, choose Release, then Run workflow. An optional `version` input sets the file names (`X.Y.Z` or `vX.Y.Z`). If it is empty, the version comes from `window/tauri.conf.json`. A manual run builds and uploads Actions artifacts only. It does not create or update a release.
3. **A pull request.** A pull request that changes this workflow, `scripts/build-linux-appimage.sh`, `scripts/install-linux.sh`, `window/tauri.conf.json`, or `window/nsis/**` builds and uploads artifacts only. It never creates or updates a release.

The pull-request trigger is there because a manual run only works from a branch after the workflow file already exists on the default branch. The pull request proves the build before that.

## What the build makes

- `UMI_<version>_x64-setup.exe` — the Windows installer. It is per user, needs no administrator, installs to `%LOCALAPPDATA%\Programs\UMI`, upgrades an older UMI in place, and leaves the memory in `%LOCALAPPDATA%\UMI` alone.
- `umi-window-<version>.exe` — the one-file Windows app, for anyone who does not want the installer.
- `UMI_<version>_amd64.AppImage` — the one-file Linux app.
- `UMI_<version>_linux.zip` — the AppImage, the Linux installer and the icon in one download.
- A SHA-256 sidecar for each of those four files.
- `SHA256SUMS` — one combined file with `hash  filename` lines for all four.

A tag with a leading `v` sets the version. Otherwise the version comes from `window/tauri.conf.json`, unless a manual run supplied one.

The Linux job runs on `ubuntu-22.04`, not a newer runner. The AppImage does not bundle glibc (the core C library), so a file built on Ubuntu 24.04 or newer would not start on older desktops.

## Checking the hashes

After downloading the files into one folder, run `sha256sum -c SHA256SUMS`. On Windows, run `certutil -hashfile UMI_<version>_x64-setup.exe SHA256` (or the loose exe) and compare it with the `.sha256` sidecar.

## Windows code signing is optional

Signing is off by default. When every setting below is present, the workflow signs the exe and the installer with Azure Artifact Signing and the release notes say both are signed. When any setting is missing, the signing steps are skipped, the build still passes, and the release notes say the Windows files are unsigned.

Secrets: `AZURE_CLIENT_ID`, `AZURE_TENANT_ID`, `AZURE_SUBSCRIPTION_ID`.

Variables: `ARTIFACT_SIGNING_ACCOUNT`, `ARTIFACT_SIGNING_PROFILE`, `ARTIFACT_SIGNING_ENDPOINT`.

Do not put a certificate or a key in this repository. Add the values in the repository settings.

## Optional copy to another repository

If `vars.RELEASES_REPO` and `secrets.RELEASES_TOKEN` are both set, a tag run also copies the files to that repository. If either is missing, the copy is skipped and the run still succeeds.

## What the release is not

This repository is private until the 10 December 2026 demo. A GitHub Release here is not a public download. This page does not give a public download address.

## What only Actions can prove

The Windows compile, the NSIS installer build, Authenticode signing, and the real release upload only run on GitHub Actions. This computer does not run them. A local AppImage build is a smoke test only. The AppImage users get is the one from the `ubuntu-22.04` job. The Windows installer is built but not installed on a real Windows PC in CI.
