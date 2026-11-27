# UMI

<p align="center">
  <img src="docs/umi-brand-reference.jpg" alt="UMI brand artwork with a wave and the line One memory, every model" width="800">
</p>

Your personal memory. On your computer. Nowhere else unless you choose to share it.

Most tools that claim to give AI “memory” either:
- forget you the moment the chat ends, or
- quietly store everything on their servers.

UMI takes a different path.

You write short notes about yourself and your work. They live in one encrypted file on your machine. When you want an AI to know you, you decide what to share and for how long:

- Copy a pack and paste it yourself
- Give an AI a temporary, revocable key through MCP

An AI never gets write access to your memory. It can only suggest an addition. You approve or reject it.

No accounts. No telemetry. No background sync. Your Windows sign-in unlocks the file locally. Copying or exporting a pack can still put that text somewhere else, so you stay in control of the next step.

This is the app, not the landing page.

## What it looks like

<p align="center">
  <img src="docs/shots/desk-quiet-locale-en.png" alt="UMI desktop app with memory and packs">
</p>

## Try it (Windows)

1. Install Rust 1.90.0 and the Microsoft C++ build tools.
2. Clone the repo.
3. From the `window` folder, run:

   ```bash
   cargo fetch --locked
   cargo run
   ```

This is an early Windows-first build. Linux and Windows CI compile the app, but CI does not open the desktop window or prove how it looks on Windows.

## The rules this project actually follows

- Memory is stored only on your device.
- Every way an AI can read memory is temporary and revocable by you.
- Revoking stops future reads. It cannot make an AI forget what it already read.
- You approve every write.
- You can see the local log of which grant read which pack and when.
- The copy says only what the code and checks really do.

Full principles are in [docs/PRINCIPLES.md](docs/PRINCIPLES.md). The real and placeholder checks are listed in [docs/CHECKS.md](docs/CHECKS.md).

## License

Licensed under the [PolyForm Noncommercial License 1.0.0](https://polyformproject.org/licenses/noncommercial/1.0.0). See [LICENSE](./LICENSE).

Noncommercial use is allowed under that license (personal, hobby, research, and many nonprofit / education / government uses). **Commercial use needs a separate license from Tristan Jenner-Parson** — email `tjparson1000@gmail.com`.

The rules are in `AGENTS.md` and `docs/PRINCIPLES.md`. The work log is `docs/PROJECT_LOG.md`. Milestone 1 is a Tauri desktop app for Windows. The spec is `docs/specs/M1.md`.

The library keeps memory in one file on the computer and builds three packs: About Me, About my work, and Both. The working copy is SQLite, a small database, held in memory. The file on disk is encrypted. The desktop window calls that library. `docs/CHECKS.md` says which checks the build really enforces, and which are still placeholders. Linux CI does not prove Windows DPAPI, the Windows function that wraps a key for the signed-in user.

CI builds the library, the encryption crate, and the window on Linux and on Windows. It does not open the window or use WebView2, the Windows component that draws the window. A person still has to run the real window before anyone says it works there. Japanese text is pending a native-speaker check.

Run the library tests with the network blocked:

```bash
cargo fetch --locked
./scripts/test-offline.sh
```

## Run the window on Windows

This is not an installer. `cargo run` downloads crates while it builds. That download is for the build, not a call the app makes. The app's approved address list stays empty. If WebView2 is missing, do not assume setup stays offline. Windows 11 already includes WebView2.

1. Install Rust 1.90.0. The file `rust-toolchain.toml` asks rustup for that compiler.
2. Install the Microsoft C++ build tools, with the "Desktop development with C++" workload.
3. Clone this repo and check out the branch.
4. From the `window` folder, run `cargo fetch --locked` and then `cargo run`. The window icon is `window/icons/icon.ico` in this repo. You do not make that file yourself. This is not an installer, so there is no separate icon step.
5. The path on the window is the memory file it opened. When `UMI_MEMORY_FILE` is unset, that file is `%LOCALAPPDATA%\UMI\memory.sqlite` on Windows, and `$XDG_DATA_HOME/UMI/memory.sqlite` on Linux, or `$HOME/.local/share/UMI/memory.sqlite` when `$XDG_DATA_HOME` is unset. The window says the file is encrypted, that Windows sign-in unlocks it with no password on Windows and a key file beside it unlocks it on Linux, and that Export all, a copied or pasted pack, and an MCP read can still leave the text in plain form somewhere else. A Japanese user name in that path is kept as the operating system gives it. To see that the file is ciphertext, open it in a hex viewer or search it for a sentence you stored: the file starts with the bytes `UMIENC1` and a zero byte, not `SQLite format 3`, and the sentence is not in the file. On Linux the key to that file is wrapped with a key-encryption key kept in a file beside it (`memory.sqlite.key`, mode 0600, owned by the user), so the memory opens again after a restart with no password; keep the two files together, because the memory file alone does not open and the key file alone is not the memory. The window's "Back up memory" button copies both files into a dated folder under `~/UMI backups/`; if the key file is missing or unreadable it refuses and writes nothing. Starting the app while signed in to Windows opens the file with no password dialog. Linux checks the same ciphertext rules with the kernel user key. They do not call DPAPI. On 16 Nov 2026 the DPAPI seal path was poked on Windows (`cargo run --example dpapi_windows_poke`: protect/unprotect, `UMIENC1` + wrap id 1, reopen with no password). That local poke does not change Linux CI. The desktop window UI was not clicked in that poke.
6. Add an item, edit it, delete it, and use Copy for About Me, About my work, and Both. Add or Save also copies the matching Me or Work pack and shows a copied popup. Save as a file is only when you want a `.md` on disk. The pack text starts with the paste warning in English and Japanese. If copy fails, the window says so and still shows the text.
7. Export all writes a text file next to the memory file, with every item in it. That is the intentional backup path. Delete all asks once, then removes the rows. The list is empty after that, and the packs say there is nothing in them yet. Delete does not wipe old bytes on disk.
8. Turn on a grant with a name, a scope, and an expiry so an AI can read one pack through MCP for a short time. It is read only. The window shows a one-time key once. Copy it then. The database keeps a hash of it, not the key. Read a pack through that grant, then look at the read log. The log names the grant, the pack, and the time. It does not show the memory text. Turn off stops the next read. Turn off all does that for every grant still on. UMI does not paste for you and does not put packs in the cloud.
9. Copy puts text on the clipboard. Paste it into the other app yourself. The pack text stays on the screen. After you turn a grant on, the window also shows lines for origin, token, and pack. Copy those lines the same way. If the clipboard fails, the text stays on the screen and the window says it was not copied. UMI does not write the other app's files and does not paste for you.
10. From the `window` folder, `cargo run -- mcp` skips the window and opens the same file the window showed when `UMI_MEMORY_FILE` is the same, or when it is unset for both. It speaks MCP on standard input and output, and it listens on 127.0.0.1 while that process is running. The listen line and the port go to the error stream. `npx @modelcontextprotocol/inspector cargo run -- mcp` opens Inspector against that command. The terminal form is `npx @modelcontextprotocol/inspector --cli --method tools/call --tool-name read_pack cargo run -- mcp`, with `--tool-arg` for `origin`, `token`, and `pack`. That download is a tool you run. It is not a call the app makes. The app's approved address list stays empty. `origin` is the value the window shows. `token` is the token the window showed once. `pack` is `me`, `work`, or `both`. Call `read_pack`, then revoke that grant in the window, then call it again. The next tool call is refused. A read that already happened is not undone. The other tool is `propose_addition`. It holds one suggestion. It does not add a memory item. `tag` is `me` or `work`. Approve and reject stay in the window. A revoked grant refuses the next propose as well. This does not paste a pack, and UMI does not edit the other app. The build does not run Inspector, so that check stays a placeholder. On 16 Nov 2026 the mcp binary path was poked on Windows (stdio and Inspector CLI: grant → read_pack → revoke → refuse). `cargo run --example mcp_windows_poke` repeats the stdio poke when `window/target/debug/umi-window.exe` is built. The desktop window UI was not clicked in that poke.

To use a different file, set `UMI_MEMORY_FILE` to a full path before `cargo run`. If that variable is unset and the Windows local app data folder is missing, the window does not create a file in the home folder.
