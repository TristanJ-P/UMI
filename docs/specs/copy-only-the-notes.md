# Copy only the notes

The project owner asked on 2 Dec 2026 for the Copy buttons to put only the packets on the clipboard, not the whole pack text.

## What changes

- Copy About me puts the `## About me` heading and its notes on the clipboard.
- Copy About my work puts the `## About my work` heading and its notes on the clipboard.
- Copy for every AI puts both sections, About me first.
- Saving an item copies the same notes text.

## What stays

- The saved `.md` file keeps the bilingual paste warning and the Pack, Date, UMI version and Size header.
- A pack read through MCP keeps the same full text.
- The paste warning stays on screen next to the Copy buttons.

## Why

The warning and the header are UMI's envelope. A person pasting into an AI chat wants the notes, not the envelope. The saved file still carries the envelope, so a saved pack still tells its reader that a pasted pack cannot be revoked.

## Checks

- `render_pack_body` returns the section text with no warning and no header.
- `tests/memory.rs` checks all three kinds, including an empty pack.
- The offline suite runs in CI.
