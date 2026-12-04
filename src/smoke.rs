//! A self-test the release build can run with no clicks: `umi-window --smoke`.
//!
//! It uses the same library calls the window's buttons use: open the memory
//! file, add a note, build the "Copy for every AI" pack, then close and open
//! the file again. The caller passes a fresh folder, so the user's real memory
//! file is never opened. Each step returns a machine name and pass or fail.
//! The window prints them. This module prints nothing.

use std::fs;
use std::path::Path;

use crate::Session;

/// The note the self-test adds. Made-up text, never real memory.
pub const SMOKE_NOTE: &str = "smoke-note-paper-boats-7f3a";

/// The internal name of the "Copy for every AI" pack.
const EVERY_AI: &str = "both";

/// One self-test step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmokeStep {
    /// A machine name for the step, for example `add_note`.
    pub name: &'static str,
    /// True when the step passed.
    pub ok: bool,
    /// A machine code when the step failed. Empty when it passed.
    pub code: String,
}

impl SmokeStep {
    fn pass(name: &'static str) -> Self {
        Self {
            name,
            ok: true,
            code: String::new(),
        }
    }

    fn fail(name: &'static str, code: &str) -> Self {
        Self {
            name,
            ok: false,
            code: code.to_string(),
        }
    }
}

/// Run the self-test in `dir`, which must be an empty folder only for this run.
///
/// `version` is the compiled program version. `shown_version` is what the
/// window's `build_version` command returns. Steps stop at the first failure
/// that leaves nothing to test, and every step run is in the list.
pub fn run_smoke(
    dir: &Path,
    en_json: &str,
    ja_json: &str,
    version: &str,
    shown_version: &str,
) -> Vec<SmokeStep> {
    let mut steps = Vec::new();
    let db = dir.join(crate::memory_file(dir).file_name().unwrap_or_default());

    // 1. Create a new encrypted memory file.
    let mut session = match Session::open(&db, en_json, ja_json, version) {
        Ok(session) if db.is_file() => {
            steps.push(SmokeStep::pass("create_encrypted_file"));
            session
        }
        Ok(_) => {
            steps.push(SmokeStep::fail("create_encrypted_file", "no_file"));
            return steps;
        }
        Err(err) => {
            steps.push(SmokeStep::fail("create_encrypted_file", err.code()));
            return steps;
        }
    };

    // 2. Add a note through the call the Save button uses.
    let page = session.add_json("work", SMOKE_NOTE);
    if page.contains(SMOKE_NOTE) {
        steps.push(SmokeStep::pass("add_note"));
    } else {
        steps.push(SmokeStep::fail("add_note", "note_missing"));
        return steps;
    }

    // 3. Build the "Copy for every AI" pack through the call the Copy button uses.
    let pack = session.pack_json(EVERY_AI);
    let full = session.pack(EVERY_AI).unwrap_or_default();
    if pack.contains(SMOKE_NOTE) && full.contains(SMOKE_NOTE) {
        steps.push(SmokeStep::pass("pack_every_ai_has_note"));
    } else {
        steps.push(SmokeStep::fail("pack_every_ai_has_note", "note_missing"));
    }

    // 4. The file on disk must not hold the note as plain text.
    match fs::read(&db) {
        Ok(bytes) if !bytes.is_empty() && !contains(&bytes, SMOKE_NOTE.as_bytes()) => {
            steps.push(SmokeStep::pass("file_is_sealed"));
        }
        Ok(_) => steps.push(SmokeStep::fail("file_is_sealed", "plain_text")),
        Err(_) => steps.push(SmokeStep::fail("file_is_sealed", "read")),
    }

    // 5. Close the file, open and decrypt it again, and find the note.
    drop(session);
    match Session::open(&db, en_json, ja_json, version) {
        Ok(again) => match again.pack_body(EVERY_AI) {
            Ok(body) if body.contains(SMOKE_NOTE) => {
                steps.push(SmokeStep::pass("reopen_and_decrypt"));
            }
            Ok(_) => steps.push(SmokeStep::fail("reopen_and_decrypt", "note_missing")),
            Err(err) => steps.push(SmokeStep::fail("reopen_and_decrypt", err.code())),
        },
        Err(err) => steps.push(SmokeStep::fail("reopen_and_decrypt", err.code())),
    }

    // 6. The version the window shows is the compiled version, and the pack says it too.
    if shown_version == version && !version.is_empty() && full.contains(version) {
        steps.push(SmokeStep::pass("build_version_matches"));
    } else {
        steps.push(SmokeStep::fail("build_version_matches", "mismatch"));
    }

    steps
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|part| part == needle)
}
