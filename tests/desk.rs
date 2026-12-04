//! The window's library calls.
//!
//! The database file is under the system temp directory.
//! These tests do not open a web view and do not need WebView2.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use umi::{absolute_memory_path, memory_file, Session};

const WARNING_EN: &str = "Anyone you paste this to can keep it. UMI cannot revoke a pasted pack.";

#[test]
fn window_calls_change_a_temp_file_and_build_the_three_packs() {
    let temp = TempDb::new();
    let db = temp.db();
    let (en, ja) = catalogs();
    let mut session = Session::open(&db, &en, &ja, env!("CARGO_PKG_VERSION")).unwrap();

    let page = session.snapshot_json().unwrap();
    assert!(page.contains("\"encrypted\":true"));
    assert!(page.contains("\"ok\":true"));
    assert!(page.contains(WARNING_EN));
    assert!(page.contains("encrypted on disk"));
    assert!(page.contains("does not ask you to type a password"));
    assert!(page.contains("ディスク上で暗号化されています"));
    assert!(page.contains("パスワードの入力を求めません"));
    assert!(!page.contains("It is not encrypted"));
    assert!(!page.contains("ordinary SQLite"));
    assert!(page.contains("\"items\":[]"));
    #[cfg(windows)]
    assert!(page.contains("\"wrap\":\"dpapi\""));
    #[cfg(target_os = "linux")]
    assert!(page.contains("\"wrap\":\"file\""));
    #[cfg(all(not(windows), not(target_os = "linux")))]
    assert!(page.contains("\"wrap\":\"session\""));

    let added = session.add_json("me", "Likes short answers.");
    assert!(added.contains("\"ok\":true"));
    assert!(added.contains("Likes short answers."));
    let me_id = last_id(&added);
    let added = session.add_json("work", "Makes paper boats.");
    assert!(added.contains("Makes paper boats."));
    let work_id = last_id(&added);

    let me = session.pack("me").unwrap();
    let work = session.pack("work").unwrap();
    let both = session.pack("both").unwrap();
    assert!(me.starts_with(WARNING_EN));
    assert!(work.starts_with(WARNING_EN));
    assert!(both.starts_with(WARNING_EN));
    assert!(me.contains("Likes short answers."));
    assert!(!me.contains("Makes paper boats."));
    assert!(work.contains("Makes paper boats."));
    assert!(!work.contains("Likes short answers."));
    assert!(both.find("## About me").unwrap() < both.find("## About my work").unwrap());
    assert_eq!(both.matches("Likes short answers.").count(), 1);
    assert!(both.contains(&format!("UMI version: {}\n", env!("CARGO_PKG_VERSION"))));

    let edited = session.edit_json(me_id, "me", "Likes short answers still.");
    assert!(edited.contains("Likes short answers still."));
    assert!(!session
        .pack("me")
        .unwrap()
        .contains("Likes short answers.\n"));

    let removed = session.delete_json(work_id);
    assert!(removed.contains("\"ok\":true"));
    assert!(!session.pack("work").unwrap().contains("Makes paper boats."));
    let missing = session.delete_json(work_id);
    assert!(missing.contains("\"ok\":false"));
    assert!(missing.contains("missing_item"));

    let bad = session.add_json("other", "nope");
    assert!(bad.contains("\"ok\":false"));

    let written = session.write_pack("me").unwrap();
    assert_temp_only(&written);
    assert_eq!(written.parent(), Some(temp.dir.as_path()));
    let text = String::from_utf8(fs::read(&written).unwrap()).unwrap();
    assert!(text.starts_with(WARNING_EN));
    assert!(text.contains("Likes short answers still."));
    assert!(!text.contains('\r'));
    assert!(text.contains(&format!("UMI version: {}\n", env!("CARGO_PKG_VERSION"))));

    let failed = Session::failure_json(&en, &ja, "no_data_dir").unwrap();
    assert!(failed.contains("\"ok\":false"));
    assert!(failed.contains("no_data_dir"));
    assert!(failed.contains("\"encrypted\":false"));
    assert!(failed.contains("\"items\":[]"));
}

#[test]
fn export_all_writes_every_row_and_delete_all_empties_the_list() {
    let temp = TempDb::new();
    let (en, ja) = catalogs();
    let mut session = Session::open(&temp.db(), &en, &ja, env!("CARGO_PKG_VERSION")).unwrap();
    session.add("me", "Likes short answers.").unwrap();
    session.add("work", "Makes paper boats.").unwrap();

    let path = session.export_all().unwrap();
    assert_temp_only(&path);
    assert_eq!(path.parent(), Some(temp.dir.as_path()));
    let dump = fs::read_to_string(&path).unwrap();
    assert!(dump.contains("Encrypting the memory file does not cover this export."));
    assert!(dump.contains("この書き出しには及びません"));
    assert!(dump.contains("Likes short answers."));
    assert!(dump.contains("Makes paper boats."));
    assert!(dump.contains("tag: me\n"));
    assert!(dump.contains("tag: work\n"));
    assert!(!dump.to_ascii_lowercase().contains("shred"));
    assert!(!dump.to_ascii_lowercase().contains("secure"));

    let page = session.delete_all_json();
    assert!(page.contains("\"ok\":true"));
    assert!(page.contains("\"items\":[]"));
    let me = session.pack("me").unwrap();
    let work = session.pack("work").unwrap();
    let both = session.pack("both").unwrap();
    assert!(!me.contains("Likes short answers."));
    assert!(!work.contains("Makes paper boats."));
    assert!(both.contains("There is nothing in this pack yet."));
    assert!(both.find("## About me").unwrap() < both.find("## About my work").unwrap());

    let empty = fs::read_to_string(session.export_all().unwrap()).unwrap();
    assert!(empty.contains("There are no items yet."));
    assert!(!empty.contains("Likes short answers."));
    assert!(!empty.contains("Makes paper boats."));

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let js = fs::read_to_string(root.join("window/ui/app.js")).unwrap();
    let start = js.find("async function removeAll").unwrap();
    let fun = &js[start..];
    let end = fun[1..]
        .find("async function")
        .map(|index| index + 1)
        .unwrap_or(fun.len());
    let fun = &fun[..end];
    assert!(fun.find("confirm").unwrap() < fun.find("\"delete_all\"").unwrap());
    let en_text = fs::read_to_string(root.join("i18n/en.json")).unwrap();
    let confirm = catalog_text(&en_text, "confirm_delete_all").to_ascii_lowercase();
    assert!(!confirm.contains("shred"));
    assert!(!confirm.contains("secure"));
    assert!(!confirm.contains("encrypt"));
}

fn catalog_text(json: &str, key: &str) -> String {
    let marker = format!("\"{key}\"");
    let start = json.find(&marker).unwrap();
    let after_key = &json[start..];
    let text_at = after_key.find("\"text\"").unwrap();
    let after_text = &after_key[text_at..];
    let open = after_text.find(": \"").unwrap() + 3;
    let close = after_text[open..].find('"').unwrap();
    after_text[open..open + close].to_string()
}

fn last_id(json: &str) -> i64 {
    let marker = "\"id\":";
    let mut rest = json;
    let mut last = None;
    while let Some(pos) = rest.find(marker) {
        let start = pos + marker.len();
        let digits = rest[start..]
            .find(|ch: char| !ch.is_ascii_digit())
            .unwrap_or(rest[start..].len());
        last = Some(rest[start..start + digits].parse().unwrap());
        rest = &rest[start + digits..];
    }
    last.expect("id")
}

#[test]
fn shown_path_is_the_file_the_window_opens() {
    let temp = TempDb::new();
    let stored = memory_file(&temp.dir);
    let opened = absolute_memory_path(&stored).unwrap();
    assert_eq!(opened, stored);
    assert_temp_only(&opened);
    let mut session = open(&temp, &opened);
    session.add("me", "Likes short answers.").unwrap();
    let page = session.snapshot_json().unwrap();
    let shown = page_path(&page);
    assert_eq!(shown, opened.to_string_lossy());
    let relative = absolute_memory_path(Path::new("memory.sqlite")).unwrap();
    assert!(relative.is_absolute());
    assert!(relative.ends_with("memory.sqlite"));
    assert!(relative.starts_with(std::env::current_dir().unwrap()));

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let shell = fs::read_to_string(root.join("window/src/main.rs")).unwrap();
    let start = shell.find("fn memory_path").unwrap();
    let rest = &shell[start..];
    let default_at = rest.find("fn default_memory_path").unwrap();
    let after_default = &rest[default_at + 1..];
    let end = default_at + 1 + after_default.find("\nfn ").unwrap_or(after_default.len());
    let fun = &rest[..end];
    assert!(fun.find("UMI_MEMORY_FILE").unwrap() < fun.find("LOCALAPPDATA").unwrap());
    assert!(fun.contains("absolute_memory_path"));
    assert!(fun.contains("memory_file"));
    assert!(shell.contains("fn open_session"));
    let mcp = shell.find("fn run_mcp").unwrap();
    let mcp_body = &shell[mcp..];
    assert!(mcp_body.contains("open_session"));
    let js = fs::read_to_string(root.join("window/ui/app.js")).unwrap();
    assert!(js.contains("page.path"));
    assert!(js.contains("same_file"));
    assert!(js.contains("page.wrap === \"dpapi\""));
    assert!(js.contains("file_encrypted_dpapi"));
    assert!(js.contains("file_encrypted_session"));
    assert!(!js.contains("file_not_encrypted"));
    let html = fs::read_to_string(root.join("window/ui/index.html")).unwrap();
    assert!(html.contains("id=\"path\""));
    assert!(html.contains("id=\"same-file\""));

    let ico = fs::read(root.join("window/icons/icon.ico")).unwrap();
    assert!(ico.starts_with(&[0, 0, 1, 0]));
    assert!(ico.len() > 22);
    let png = fs::read(root.join("window/icons/icon.png")).unwrap();
    assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
    let conf = fs::read_to_string(root.join("window/tauri.conf.json")).unwrap();
    assert!(conf.contains("icons/icon.ico"));
    assert!(conf.contains("icons/icon.png"));
    assert!(conf.contains("\"active\": true"));
    let build = fs::read_to_string(root.join("window/build.rs")).unwrap();
    assert!(!build.contains("icon.ico"));
    let en = fs::read_to_string(root.join("i18n/en.json")).unwrap();
    assert!(en.contains("This path is the memory file this window opened."));
    assert!(en.contains("The next tool call is refused."));
}

fn page_path(page: &str) -> String {
    let marker = "\"path\":\"";
    let start = page.find(marker).unwrap() + marker.len();
    let rest = &page[start..];
    // Unescape JSON so Windows paths with \\?\ match the real PathBuf.
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => break,
            '\\' => match chars.next() {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            },
            other => out.push(other),
        }
    }
    out
}

fn open(temp: &TempDb, path: &Path) -> Session {
    let _ = temp;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let en = fs::read_to_string(root.join("i18n/en.json")).unwrap();
    let ja = fs::read_to_string(root.join("i18n/ja.json")).unwrap();
    Session::open(path, &en, &ja, env!("CARGO_PKG_VERSION")).unwrap()
}

#[test]
fn paste_only_shows_text_and_does_not_write_another_app() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let js = fs::read_to_string(root.join("window/ui/app.js")).unwrap();
    let html = fs::read_to_string(root.join("window/ui/index.html")).unwrap();
    assert!(html.contains("id=\"paste-lines\""));
    assert!(html.contains("id=\"copy-lines\""));
    assert!(html.contains("id=\"pack\""));
    assert!(html.contains("id=\"copy-popup\""));
    assert!(html.contains("id=\"pack-path-note\""));
    let lines = function_body(&js, "async function copyLines");
    let pack = function_body(&js, "async function copyPack");
    let after_save = function_body(&js, "async function copyPackAfterSave");
    assert!(lines.find("writeText").unwrap() < lines.find("copied_lines").unwrap());
    assert!(lines.find("copied_lines").unwrap() < lines.find("catch").unwrap());
    assert!(pack.find("setPackPreview").unwrap() < pack.find("writeText").unwrap());
    assert!(pack.find("writeText").unwrap() < pack.find("copied_pack").unwrap());
    assert!(pack.find("copied_pack").unwrap() < pack.find("catch").unwrap());
    assert!(after_save.find("setPackPreview").unwrap() < after_save.find("writeText").unwrap());
    assert!(after_save.find("writeText").unwrap() < after_save.find("copied_on_save").unwrap());
    assert!(after_save.find("copied_on_save").unwrap() < after_save.find("catch").unwrap());
    assert!(after_save.contains("clipboard_failed"));
    assert!(pack.contains("clipboard_failed"));
    assert!(lines.contains("clipboard_failed"));
    assert!(js.contains("copyPackAfterSave(tag)"));
    assert!(js.contains("pack_path_note"));
    assert!(js.contains("grant_paste_manual"));
    assert!(js.contains("setTimeout(hideCopiedPopup, 10000)"));
    assert!(js.contains("packForActiveLang"));
    assert!(js.contains("saveInlineEdit"));
    assert!(html.contains("id=\"brand-logo\""));
    assert!(html.contains("logo.js"));
    for banned in [".cursor", "claude", "mcp.json", "writeFile", "fs.write"] {
        assert!(!js.contains(banned), "{banned}");
        assert!(!html.contains(banned), "{banned}");
    }
    let en = fs::read_to_string(root.join("i18n/en.json")).unwrap();
    let ja = fs::read_to_string(root.join("i18n/ja.json")).unwrap();
    assert!(en.contains("You paste it into the other app yourself."));
    assert!(en.contains("Copy is the normal way to take a pack."));
    assert!(en.contains("Let an AI read one of your packs through MCP"));
    assert!(en.contains("does not put packs in the cloud"));
    assert!(en.contains("Saved. The matching pack is on the clipboard."));
    assert!(en.contains("Save this pack as text"));
    assert!(en.contains("\"text\": \"About me\""));
    assert!(en.contains("\"text\": \"About my work\""));
    assert!(en.contains("Copied. Windows clipboard history may keep it."));
    assert!(js.contains("showCopiedPopup(\"copied_pack\")"));
    assert!(js.contains("pasteLines(page.token, scope)"));
    assert!(html.contains("id=\"empty-intro\""));
    assert!(html.contains("id=\"grant-advanced\""));
    assert!(html.contains("id=\"strip-toggle\""));
    assert!(js.contains("toggleStripAside"));
    assert!(js.contains("umi-strip"));
    let css = fs::read_to_string(root.join("window/ui/app.css")).unwrap();
    assert!(css.contains(":focus-visible"));
    assert!(css.contains("grid-template-columns: minmax(0, 1fr) 22rem"));
    assert!(css.contains("body.strip-aside"));
    assert!(en.contains("\"strip_hide\""));
    assert!(en.contains("Text viewer"));
    assert!(en.contains("\"strip_show\""));
    assert!(en.contains("Show packs"));
    assert!(ja.contains("\"paste_only\""));
    assert!(ja.contains("\"copied_on_save\""));
    assert!(ja.contains("\"pack_path_note\""));
    assert!(ja.contains("\"strip_hide\""));
    assert!(ja.contains("\"strip_show\""));
    assert!(ja.contains("native_speaker_check\": \"pending\""));
    assert!(!ja.contains("\"checked\""));
}

fn function_body(source: &str, name: &str) -> String {
    let start = source.find(name).unwrap();
    let rest = &source[start..];
    let end = rest[1..]
        .find("\nasync function")
        .or_else(|| rest[1..].find("\nfunction "))
        .map(|index| index + 1)
        .unwrap_or(rest.len());
    rest[..end].to_string()
}

#[test]
fn memory_file_stays_under_the_folder_it_is_given() {
    let temp = TempDb::new();
    let path = memory_file(&temp.dir);
    assert_eq!(path, temp.dir.join("UMI").join("memory.sqlite"));
    assert!(!path.exists());
    assert_temp_only(&path);
}

#[test]
fn shell_does_not_rebuild_store_or_pack_text() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let session = fs::read_to_string(root.join("src/session.rs")).unwrap();
    assert!(session.contains("render_pack"));
    assert!(session.contains("Store::open"));
    assert!(!session.contains("## "));
    assert!(!session.contains(WARNING_EN));
    assert!(!session.contains("LOCALAPPDATA"));

    let mut rust = Vec::new();
    walk_rust(&root.join("src"), &mut rust);
    for path in rust {
        let text = fs::read_to_string(&path).unwrap();
        assert!(
            !text.contains("LOCALAPPDATA"),
            "{} reads the Windows app-data variable",
            path.display()
        );
    }

    let shell = fs::read_to_string(root.join("window/src/main.rs")).unwrap();
    assert!(shell.contains("Session::open"));
    assert!(shell.contains("LOCALAPPDATA"));
    assert!(!shell.contains("render_pack"));
    assert!(!shell.contains("insert into"));
    for relative in [
        "window/src/main.rs",
        "window/ui/index.html",
        "window/ui/app.js",
        "window/ui/app.css",
        "window/ui/logo.js",
        "window/tauri.conf.json",
        "window/capabilities/default.json",
    ] {
        let text = fs::read_to_string(root.join(relative)).unwrap();
        assert!(!text.contains(WARNING_EN), "{relative}");
        assert!(!text.contains("About Me"), "{relative}");
        assert!(!text.contains("http://"), "{relative}");
        assert!(!text.contains("https://"), "{relative}");
        assert!(!text.contains("localhost"), "{relative}");
        assert!(!text.contains("innerHTML"), "{relative}");
    }

    let library = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let window = fs::read_to_string(root.join("window/Cargo.toml")).unwrap();
    assert!(library.contains("version = \"0.1.4\""));
    assert!(window.contains("version = \"0.1.4\""));
}

/// Every command the window registers must be named in `window/build.rs` and
/// allowed in the capability file. `build.rs` defines an app manifest, so a
/// command missing from either is refused at run time ("not allowed by ACL")
/// and the page's `invoke` fails without any build error.
#[test]
fn every_window_command_is_in_the_manifest_and_the_capability() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let main = fs::read_to_string(root.join("window/src/main.rs")).unwrap();
    let build = fs::read_to_string(root.join("window/build.rs")).unwrap();
    let capability = fs::read_to_string(root.join("window/capabilities/default.json")).unwrap();

    let mut commands = Vec::new();
    let mut lines = main.lines();
    while let Some(line) = lines.next() {
        if line.trim() != "#[tauri::command]" {
            continue;
        }
        let signature = lines.next().unwrap().trim();
        let name = signature
            .trim_start_matches("async ")
            .trim_start_matches("fn ")
            .split('(')
            .next()
            .unwrap();
        commands.push(name.to_string());
    }
    assert!(commands.len() >= 18, "found {commands:?}");

    for name in commands {
        assert!(build.contains(&format!("\"{name}\"")), "build.rs: {name}");
        let permission = format!("\"allow-{}\"", name.replace('_', "-"));
        assert!(capability.contains(&permission), "capability: {name}");
    }
}

fn catalogs() -> (String, String) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    (
        fs::read_to_string(root.join("i18n/en.json")).unwrap(),
        fs::read_to_string(root.join("i18n/ja.json")).unwrap(),
    )
}

struct TempDb {
    dir: PathBuf,
}

impl TempDb {
    fn new() -> Self {
        let temp = std::env::temp_dir().canonicalize().expect("temp directory");
        assert_temp_only(&temp);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let ticket = TICKET.fetch_add(1, Ordering::Relaxed);
        let dir = temp.join(format!(
            "umi-window-{}-{}-{}",
            std::process::id(),
            nanos,
            ticket
        ));
        assert_temp_only(&dir);
        fs::create_dir_all(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();
        assert_temp_only(&dir);
        Self { dir }
    }

    fn db(&self) -> PathBuf {
        let path = self.dir.join("memory.sqlite");
        assert_temp_only(&path);
        path
    }
}

impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

static TICKET: AtomicU64 = AtomicU64::new(1);

fn assert_temp_only(path: &Path) {
    // Windows canonicalize adds a \\?\ prefix; temp_dir() often does not.
    // Compare stripped forms so export/copy tests can prove on Windows.
    // Windows runners can report temp_dir() as an 8.3 short path
    // (C:\Users\RUNNER~1\...) while canonicalize() expands it to the long
    // name, so accept either form of the temp directory.
    let path = strip_verbatim(path);
    let raw_temp = std::env::temp_dir();
    let temp = strip_verbatim(&raw_temp);
    let canonical_temp = raw_temp
        .canonicalize()
        .map(|p| strip_verbatim(&p))
        .unwrap_or_else(|_| temp.clone());
    assert!(
        path.starts_with(&temp) || path.starts_with(&canonical_temp),
        "{} is outside the temp directory {} ({})",
        path.display(),
        temp.display(),
        canonical_temp.display()
    );
    if let Some(home) = std::env::var_os("HOME") {
        let home = strip_verbatim(&PathBuf::from(home));
        assert!(
            !path.starts_with(&home),
            "{} is under the home directory",
            path.display()
        );
    }
    // On Windows, Temp lives under LocalAppData. Refuse the real UMI data
    // folder only — not every LocalAppData path.
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let umi = strip_verbatim(&PathBuf::from(local).join("UMI"));
        assert!(
            !path.starts_with(&umi),
            "{} is under the real UMI data folder",
            path.display()
        );
    }
}

fn strip_verbatim(path: &Path) -> PathBuf {
    let rendered = path.to_string_lossy();
    if let Some(rest) = rendered.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

fn walk_rust(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            walk_rust(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}
