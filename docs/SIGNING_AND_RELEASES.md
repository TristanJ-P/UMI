# Signing and GitHub Releases

This describes how to publish the Windows app so people can install it from GitHub, and how to code-sign it when a certificate is ready. Nothing in this file should be pasted with a real key or password.

The workflow file lives at `docs/workflows/release.yml` in this pull request, not yet under `.github/workflows`. The current GitHub login cannot add workflow files. After you merge, copy that file to `.github/workflows/release.yml` on `main` (or ask me to do it once GitHub access includes the `workflow` scope). Until then, the Actions tab will not run it.

## What the Release workflow does

`docs/workflows/release.yml` runs when you push a tag such as `v0.1.1`, or when you start **Release** from the Actions tab and type that tag.

It will:

1. Build `window` in release mode on a Windows runner (native, no Docker).
2. Name the file `umi-window-0.1.1.exe` from the tag.
3. Sign that file **only if** Azure Artifact Signing settings are present. If they are missing, the build still succeeds and the file stays unsigned.
4. Write a SHA-256 sidecar file and short release notes.
5. Attach both files to a GitHub Release on this repo.

This repo is private, so that Release is also private. Only people who can see the repo can download it. That is not a public install path yet.

## A public GitHub install

Do not change visibility, and do not create a new repo, until Tristan says so. The three options are:

1. **Create a public releases-only repo**, for example `TristanJ-P/UMI-releases`, and leave this source repo private. This is the usual approach. After that repo exists, add a repository variable `RELEASES_REPO` with the value `TristanJ-P/UMI-releases`, and a secret `RELEASES_TOKEN`. The token should be a fine-grained personal access token (or a GitHub App token) that can create releases only on the public repo. Store it in this repo’s Actions secrets, never in chat or in git. The workflow will then copy the same files to the public repo. The public install URL looks like `https://github.com/TristanJ-P/UMI-releases/releases/latest`.
2. **Make this repo public.** GitHub Releases on this repo would then be public, and the source would be public too. The licence is PolyForm Noncommercial, which is not an OSI-approved open-source licence, so free SignPath or Certum Open Source signing would still not apply.
3. **Add winget later.** The Windows Package Manager needs a public HTTPS URL to the installer, then a manifest pull request to `microsoft/winget-pkgs`. A template is in `docs/winget/TristanJ-P.UMI.yaml`. Do not send that pull request until a public URL exists and you want winget listed.

A GitHub.com Releases URL often looks more trustworthy than a raw storage link, but Chrome can still warn about a new unsigned `.exe`.

Once a public Releases URL exists, set `VITE_GITHUB_RELEASE_URL` on the landing site (Bolt) and, after redeploying the email function, `DOWNLOAD_GITHUB_URL` in Supabase, so the site and the signup email can show “Download from GitHub”.

## Starting a release

From a machine that can push to this repo:

```bash
git tag v0.1.1
git push origin v0.1.1
```

Or open **Actions → Release → Run workflow** and type `v0.1.1`. Use a new tag for each file you want people to download. Do not reuse a tag for a different binary if you can avoid it: checksums and reputation are tied to the exact file.

## Code signing (when you have a certificate)

The workflow is ready for **Azure Artifact Signing** (the service formerly called Trusted Signing), using `azure/artifact-signing-action@v2` and sign-in through OpenID Connect. You would add:

- Secrets: `AZURE_CLIENT_ID`, `AZURE_TENANT_ID`, `AZURE_SUBSCRIPTION_ID`
- Variables: `ARTIFACT_SIGNING_ACCOUNT`, `ARTIFACT_SIGNING_PROFILE`, `ARTIFACT_SIGNING_ENDPOINT` (the endpoint must match the Azure region of the signing account, for example `https://eus.codesigning.azure.net/`)

The app registration needs the Artifact Signing Certificate Profile Signer role, and a federated credential for this repo. The Basic plan is $9.99/month for 5,000 signatures. **UK organisations can use it. UK individual developers cannot** — Microsoft currently limits individual Public Trust validation to the United States and Canada.

For a UK individual, a practical paid option is an SSL.com Individual Validation certificate ($129/year) plus eSigner cloud signing (from $20/month or $180/year, with 30 days free on a new certificate). That can also be wired into this workflow later. Do not put the certificate or API keys in git.

EV certificates no longer give instant SmartScreen reputation (Microsoft changed this in 2024). Signing still shows a publisher name, and later builds can inherit reputation if you keep the same signing identity.

## What this workflow does not do

- It does not make this repo public.
- It does not create `UMI-releases` or any other repo.
- It does not change Bolt, Vercel, or Supabase settings.
- It does not submit the file to Google or Microsoft review forms.
- It does not enable the Microsoft Store / MSIX path. That is a separate piece of work (`bundle` is currently off in `window/tauri.conf.json`).
