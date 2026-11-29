# Spec: call the "Both" pack "For every AI"

Status: proposed, 29 November 2026. For review before merge.

## Problem

The third pack is called **Both**. That says how it is built, not what it is for. Someone who has not read the help text has to guess whether "Both" means both lists, both people, or something else.

## What changes

The pack keeps the same contents and behaviour. Only the name changes.

- Pack heading, counts and scope lists: **For every AI**
- Copy button: **Copy for every AI**
- Grant scope: **Read every pack**

Japanese, pending a native-speaker check:

- すべてのAIに
- すべてのAIにコピー
- すべてのパックを読む

## What does not change

- The pack still holds every About me note, then every About my work note.
- Copying, saving, granting and revoking work exactly as before.
- No key, scope or grant identifier changes; the internal name stays `both`.

## How it is checked

- The pack-text test expects the new heading in all three cases (full, empty, one tag only).
- Both language catalogs hold the same keys, and the Japanese is marked for a native speaker.
- The full test suite runs in CI.
