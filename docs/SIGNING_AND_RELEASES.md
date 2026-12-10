# Signing and releases

This page explains how UMI builds its downloadable files in GitHub Actions and how optional Windows code signing fits in. It names settings only. It never holds a key, a certificate, or a password.

The workflow file is `.github/workflows/release.yml`.

## The three triggers

1. **A version tag.** Push a tag such as `v0.1.1`. The workflow builds the Windows exe and the Linux AppImage, then creates the GitHub Release for that tag as a **draft** and attaches the files. The release smoke test (below) runs on those same files. Only when Windows and Linux both pass, and the draft's files match `SHA256SUMS`, is the draft published. If a release for the tag already exists and is published, it is turned back into a draft before its files are replaced, so it goes through the same gate. Before publishing, the `SHA256SUMS` of the files the smoke tests ran on is compared byte for byte with the draft's copy, then the draft's files are checked against it.

   Re-running a tag takes the live release down to a draft for a few minutes, until the smoke tests pass and it is published again. During that time `/releases/latest` and any download or QR link that points at the latest release miss it. Files with old names left on a release from an earlier build stay attached; the check only covers the current exe, AppImage, Linux zip and `SHA256SUMS`.
2. **A manual run.** Open Actions, choose Release, then Run workflow. An optional `version` input sets the file names (`X.Y.Z` or `vX.Y.Z`). If it is empty, the version comes from `window/tauri.conf.json`. A manual run builds and uploads Actions artifacts, then runs the release smoke test on them. It does not create or update a release.
3. **A pull request.** A pull request that changes this workflow, `.github/workflows/release-smoke.yml`, `scripts/build-linux-appimage.sh`, or `scripts/install-linux.sh` builds and uploads artifacts, then runs the release smoke test on them. It never creates or updates a release.

The pull-request trigger is there because a manual run only works from a branch after the workflow file already exists on the default branch. The pull request proves the build before that.

## What the build makes

- `umi-window-<version>.exe`, the one-file Windows app.
- `UMI_<version>_amd64.AppImage`, the one-file Linux app.
- A SHA-256 sidecar for each file.
- `SHA256SUMS`, one combined file with `hash  filename` lines for both files.

A tag with a leading `v` sets the version. Otherwise the version comes from `window/tauri.conf.json`, unless a manual run supplied one.

The Linux job runs on `ubuntu-22.04`, not a newer runner. The AppImage does not bundle glibc (the core C library), so a file built on Ubuntu 24.04 or newer would not start on older desktops.

## Checking the hashes

After downloading the files into one folder, run `sha256sum -c SHA256SUMS`. On Windows, run `certutil -hashfile umi-window-<version>.exe SHA256` and compare it with the `.sha256` sidecar.

## The release smoke test

The workflow file is `.github/workflows/release-smoke.yml`. It proves the files a person downloads really start. It runs on `windows-latest` and `ubuntu-latest`. The app must behave the same on both; the install stays native to each, so Windows runs the portable exe and Linux runs the AppImage with `--appimage-extract-and-run`, the way the release notes say.

Each side:

1. Downloads the files for a published release tag, or the artifacts of a Release run. The workflow is read-only, so it cannot see drafts; the tag run tests its own artifacts instead.
2. Checks the file against `SHA256SUMS`.
3. Runs `umi-window --smoke` (the AppImage passes the flag through). The self-test makes a new folder under the system temp folder, creates an encrypted memory file there, adds a made-up note, builds the "Copy for every AI" pack and checks the note is in it, checks the file on disk does not hold the note as plain text, closes and reopens the file, and checks the version the window shows. It prints one `PASS` or `FAIL` line per step, deletes the folder and exits 0 or 1. It never opens the real memory file. On Windows the release exe has no console of its own, so the self-test joins the console that started it (`umi-console`, two Windows calls: `GetStdHandle` and `AttachConsole`).
4. Opens the real window with a throwaway memory file, waits 15 seconds, checks the process is still running and a window titled UMI exists, and takes a full-screen screenshot. Linux uses a virtual display (Xvfb).
5. Uploads the screenshot and logs as the `smoke-windows` and `smoke-linux` artifacts and writes PASS or FAIL per step in the run summary.

Run it by hand from Actions → Release smoke → Run workflow, with a `tag` (for example `v0.1.4`; empty means the latest published release) or a Release `run_id`. From a terminal: `gh workflow run release-smoke.yml -f tag=v0.1.4`. For v0.1.4 and older, which have no `--smoke` mode, the self-test is skipped by itself and the window check still runs. A pull request that changes the smoke workflow checks the latest published release, window only.

What it cannot prove: the GitHub Windows machine already has Microsoft WebView2, which the window needs, so a very old or bare Windows PC without it is not tested. SmartScreen, the warning for an unsigned file, does not appear on the runner. The Linux runner has to be given the desktop graphics libraries (EGL and GL) that every desktop already has; the AppImage does not bundle them. Nothing is clicked inside the window. One manual run on a real Windows PC before a public launch is still worth doing.

## Windows code signing is optional

Signing is off by default. When every setting below is present, the workflow signs the exe with Azure Artifact Signing and the release notes say it is signed. When any setting is missing, the signing steps are skipped, the build still passes, and the release notes say the file is unsigned.

Secrets: `AZURE_CLIENT_ID`, `AZURE_TENANT_ID`, `AZURE_SUBSCRIPTION_ID`.

Variables: `ARTIFACT_SIGNING_ACCOUNT`, `ARTIFACT_SIGNING_PROFILE`, `ARTIFACT_SIGNING_ENDPOINT`.

Do not put a certificate or a key in this repository. Add the values in the repository settings.

## Optional copy to another repository

If `vars.RELEASES_REPO` and `secrets.RELEASES_TOKEN` are both set, a tag run also copies the files to that repository, after both smoke tests pass and the draft is published. If either is missing, the copy is skipped and the run still succeeds.

## The macOS preview

A tag run also builds a macOS app on one `macos-15` (Apple Silicon) runner with `scripts/build-macos-app.sh`, then runs `--smoke` on the Apple Silicon slice there and on the Intel slice on a `macos-15-intel` runner. Both are standard runners, free on a public repository; no larger billed size is used. The result is `UMI_<version>_macos.zip` with its own `.sha256` file. It is ad hoc signed and not notarized, so macOS blocks the first launch and the notes tell the user how to open it.

The Mac zip is attached after the release goes live, by the `publish-macos` job. That way a slow or failed Mac job never holds back the Windows and Linux files. If it fails, the release stays live without a Mac file and the notes do not mention macOS. The Mac zip is not in `SHA256SUMS`. A manual run and a pull request build and test it but never attach it.

## What the release is not

This repository is private until the 10 December 2026 demo. A GitHub Release here is not a public download. This page does not give a public download address.

## What only Actions can prove

The Windows compile, Authenticode signing, and the real release upload only run on GitHub Actions. This computer does not run them. A local AppImage build is a smoke test only. The AppImage users get is the one from the `ubuntu-22.04` job.
