# Spec: rename the save actions so they stop reading alike

Status: proposed, 29 November 2026. For review before merge.

## Problem

Three actions look like the same action:

- **Save as file…** (three identical buttons, one per pack) writes one pack as **plain text**.
- **Export all** writes **every note** as **plain text**.
- **Back up memory** copies the **encrypted** memory file and its key.

The difference that matters to a user — readable by anyone, or protected — is the part the labels hide. "Save", "export" and "back up" all land in one mental bucket.

## What changes

Wording and placement only. Nothing about what the buttons do changes.

1. Each pack button becomes **Save this pack as text…** (one pack, and it says text).
2. **Back up memory** becomes **Back up encrypted memory…**.
3. **Export all** becomes **Export all notes as text…**.
4. The two "keep" actions move into one group at the bottom of the memory column, under a **Keep a copy** heading:
   - **Back up encrypted memory…** first (the safe one),
   - **Export all notes as text…** second,
   - with the warning **Plain text. Anyone who opens it can read your notes.** visible under it.
5. The export result now shows under the export button, not in the packs column.

This also takes the backup button out of the sticky packs panel, which removes one cause of it being pushed off-screen in a short window.

## What does not change

- The handlers, the files written, the encryption and the backup contents.
- The three packs, the grants, the read log.
- No new settings, no merge of the buttons into one chooser, no rename of the "Both" pack.

## How it is checked

- Both language catalogs have the same keys, and every Japanese string is marked for a native speaker.
- Every label id used by the window exists in the markup.
- The old labels appear nowhere in the interface.
- The build and the string checks run in CI.
