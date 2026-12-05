//! The `--smoke` self-test the release build runs.
//!
//! The memory file is under the system temp directory. Made-up data only.
//! No web view is opened.

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use umi::{run_smoke, Session, SMOKE_NOTE};

const STEPS: [&str; 6] = [
    "create_encrypted_file",
    "add_note",
    "pack_every_ai_has_note",
    "file_is_sealed",
    "reopen_and_decrypt",
    "build_version_matches",
];

#[test]
fn smoke_passes_every_step_in_a_fresh_folder() {
    let temp = TempDir::new("pass");
    let (en, ja) = catalogs();
    let version = env!("CARGO_PKG_VERSION");
    let steps = run_smoke(&temp.0, &en, &ja, version, version);
    let names: Vec<&str> = steps.iter().map(|step| step.name).collect();
    assert_eq!(names, STEPS);
    for step in &steps {
        assert!(step.ok, "{} failed: {}", step.name, step.code);
        assert!(step.code.is_empty());
    }

    // The file it made opens with the normal call and holds only the made-up note.
    let db = temp.0.join("memory.sqlite");
    assert!(db.is_file());
    let session = Session::open(&db, &en, &ja, version).unwrap();
    let body = session.pack_body("both").unwrap();
    assert!(body.contains(SMOKE_NOTE));
}

#[test]
fn smoke_fails_when_the_shown_version_is_wrong() {
    let temp = TempDir::new("version");
    let (en, ja) = catalogs();
    let steps = run_smoke(&temp.0, &en, &ja, env!("CARGO_PKG_VERSION"), "0.0.0");
    let last = steps.last().unwrap();
    assert_eq!(last.name, "build_version_matches");
    assert!(!last.ok);
    assert!(steps[..steps.len() - 1].iter().all(|step| step.ok));
}

#[test]
fn smoke_fails_when_the_folder_already_holds_a_memory_file_in_use() {
    let temp = TempDir::new("busy");
    let (en, ja) = catalogs();
    let version = env!("CARGO_PKG_VERSION");
    let _held = Session::open(&temp.0.join("memory.sqlite"), &en, &ja, version).unwrap();
    let steps = run_smoke(&temp.0, &en, &ja, version, version);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].name, "create_encrypted_file");
    assert!(!steps[0].ok);
}

/// The window must run the self-test before it opens the real memory file or a window.
#[test]
fn window_runs_smoke_before_the_real_file_and_the_window() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let shell = fs::read_to_string(root.join("window/src/main.rs")).unwrap();
    let smoke = shell.find("\"--smoke\"").unwrap();
    assert!(smoke < shell.find("open_session()").unwrap());
    assert!(smoke < shell.find("tauri::Builder").unwrap());
    let start = shell.find("fn run_smoke_mode").unwrap();
    let rest = &shell[start..];
    let body = &rest[..rest[1..].find("\nfn ").map_or(rest.len(), |at| at + 1)];
    assert!(body.contains("temp_dir"));
    assert!(body.contains("run_smoke"));
    assert!(body.contains("build_version()"));
    assert!(body.contains("remove_dir_all"));
    assert!(!body.contains("memory_path"));
    assert!(!body.contains("UMI_MEMORY_FILE"));
    assert!(!body.contains("LOCALAPPDATA"));
}

fn catalogs() -> (String, String) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    (
        fs::read_to_string(root.join("i18n/en.json")).unwrap(),
        fs::read_to_string(root.join("i18n/ja.json")).unwrap(),
    )
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "umi-smoke-test-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
