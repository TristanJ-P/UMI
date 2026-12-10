//! The desktop window.
//!
//! This file opens the window and forwards button calls to the library.
//! It does not store items and it does not build pack text.
//! On Windows the file is under the local app data folder. On macOS it is
//! under `~/Library/Application Support`. On Linux it is under
//! `$XDG_DATA_HOME`, or `$HOME/.local/share` when that is unset.
//! Set UMI_MEMORY_FILE to a full path to use a different file.
//!
//! `umi-window --smoke` runs a self-test with no window and no clicks. It
//! uses a new folder under the system temp folder, never the real memory
//! file, prints one PASS or FAIL line per step and exits 0 or 1.

#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::BufRead;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::Manager;
use umi::{absolute_memory_path, catalog_text, memory_file, Session};

const EN: &str = include_str!("../../i18n/en.json");
const JA: &str = include_str!("../../i18n/ja.json");
const VERSION: &str = env!("CARGO_PKG_VERSION");

struct AppState {
    /// Shared with the window MCP thread so both use one Session.
    inner: Arc<Mutex<Boot>>,
}

enum Boot {
    Ready(Box<Session>),
    Failed(String),
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--smoke") {
        std::process::exit(run_smoke_mode());
    }
    if std::env::args().nth(1).as_deref() == Some("mcp") {
        if run_mcp().is_err() {
            std::process::exit(1);
        }
        return;
    }
    let boot = match open_session() {
        Ok(session) => Boot::Ready(Box::new(session)),
        Err(code) => Boot::Failed(code),
    };
    let shared = Arc::new(Mutex::new(boot));
    if matches!(
        &*shared.lock().unwrap_or_else(|p| p.into_inner()),
        Boot::Ready(_)
    ) {
        let _ = start_window_mcp(Arc::clone(&shared));
    }
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .manage(AppState {
            inner: Arc::clone(&shared),
        })
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                if let Ok(title) = catalog_text(EN, "window_title") {
                    let _ = window.set_title(&title);
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            build_version,
            snapshot,
            add_item,
            suggest_addition,
            propose_with_grant,
            approve_suggestion,
            reject_suggestion,
            edit_item,
            delete_item,
            delete_all,
            export_all,
            backup_memory,
            create_grant,
            revoke_grant,
            revoke_all_grants,
            read_grant,
            make_pack,
            save_pack
        ])
        .run(tauri::generate_context!());
    if app.is_err() {
        std::process::exit(1);
    }
}

/// The `--smoke` self-test. Returns the process exit code.
///
/// The folder is new and under the system temp folder, so the user's memory
/// file is never opened. The steps are the library calls the buttons use.
fn run_smoke_mode() -> i32 {
    umi_console::attach_parent_console();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("umi-smoke-{}-{nanos}", std::process::id()));
    println!("umi-window {VERSION} smoke");
    println!("folder {}", dir.display());
    if std::fs::create_dir_all(&dir).is_err() {
        println!("FAIL temp_folder");
        println!("FAIL smoke");
        return 1;
    }
    println!("PASS temp_folder");
    let steps = umi::run_smoke(&dir, EN, JA, VERSION, &build_version());
    let mut ok = steps.len() == 6;
    for step in &steps {
        if step.ok {
            println!("PASS {}", step.name);
        } else {
            ok = false;
            println!("FAIL {} {}", step.name, step.code);
        }
    }
    if std::fs::remove_dir_all(&dir).is_ok() {
        println!("PASS clean_up");
    } else {
        ok = false;
        println!("FAIL clean_up");
    }
    if ok {
        println!("PASS smoke");
        0
    } else {
        println!("FAIL smoke");
        1
    }
}

/// Headless MCP only. Refused while the window already holds the memory file.
fn run_mcp() -> Result<(), String> {
    let session = open_session()?;
    let shared = Arc::new(Mutex::new(session));
    let (origin, listen, description, propose) = mcp_phrases()?;
    let bound = umi::network::Loopback::bind().map_err(|_| "bind".to_string())?;
    let port = bound.port().map_err(|_| "bind".to_string())?;
    eprintln!("{listen}");
    eprintln!("{port}");
    spawn_http_loop(
        bound,
        Arc::clone(&shared),
        origin.clone(),
        description.clone(),
        propose.clone(),
    );
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let line = line.map_err(|_| "read".to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let mut session = shared.lock().unwrap_or_else(|poison| poison.into_inner());
        let info = umi::network::ReadInfo {
            origin: &origin,
            description: &description,
            propose: &propose,
            version: VERSION,
        };
        if let Some(answer) = umi::network::answer_mcp(&line, &info, |call| match call {
            umi::network::McpCall::Read { token, pack } => session
                .read_with_token(&token, &pack)
                .map(umi::network::McpDone::Pack),
            umi::network::McpCall::Propose { token, tag, body } => session
                .propose_with_token(&token, &tag, &body)
                .map(|()| umi::network::McpDone::Held),
        }) {
            println!("{answer}");
            let _ = std::io::Write::flush(&mut std::io::stdout());
        }
    }
    std::process::exit(0);
}

/// Same Session as the window buttons, revoke in the window sticks for MCP.
fn start_window_mcp(boot: Arc<Mutex<Boot>>) -> Result<(), String> {
    let (origin, listen, description, propose) = mcp_phrases()?;
    let bound = umi::network::Loopback::bind().map_err(|_| "bind".to_string())?;
    let port = bound.port().map_err(|_| "bind".to_string())?;
    eprintln!("{listen}");
    eprintln!("{port}");
    let origin_thread = origin;
    let description_thread = description;
    let propose_thread = propose;
    std::thread::spawn(move || loop {
        let info = umi::network::ReadInfo {
            origin: &origin_thread,
            description: &description_thread,
            propose: &propose_thread,
            version: VERSION,
        };
        let boot = Arc::clone(&boot);
        let _ = bound.serve_one(&info, |call| {
            let mut boot = boot.lock().unwrap_or_else(|poison| poison.into_inner());
            match &mut *boot {
                Boot::Ready(session) => match call {
                    umi::network::McpCall::Read { token, pack } => session
                        .read_with_token(&token, &pack)
                        .map(umi::network::McpDone::Pack),
                    umi::network::McpCall::Propose { token, tag, body } => session
                        .propose_with_token(&token, &tag, &body)
                        .map(|()| umi::network::McpDone::Held),
                },
                Boot::Failed(_) => Err(umi::Error::new(umi::ErrorKind::Open, "in_use")),
            }
        });
    });
    Ok(())
}

fn spawn_http_loop(
    bound: umi::network::Loopback,
    shared: Arc<Mutex<Session>>,
    origin: String,
    description: String,
    propose: String,
) {
    std::thread::spawn(move || loop {
        let info = umi::network::ReadInfo {
            origin: &origin,
            description: &description,
            propose: &propose,
            version: VERSION,
        };
        let shared = Arc::clone(&shared);
        let _ = bound.serve_one(&info, |call| {
            let mut session = shared.lock().unwrap_or_else(|poison| poison.into_inner());
            match call {
                umi::network::McpCall::Read { token, pack } => session
                    .read_with_token(&token, &pack)
                    .map(umi::network::McpDone::Pack),
                umi::network::McpCall::Propose { token, tag, body } => session
                    .propose_with_token(&token, &tag, &body)
                    .map(|()| umi::network::McpDone::Held),
            }
        });
    });
}

fn mcp_phrases() -> Result<(String, String, String, String), String> {
    Ok((
        catalog_text(EN, "mcp_origin").map_err(|err| err.code().to_string())?,
        catalog_text(EN, "mcp_listen").map_err(|err| err.code().to_string())?,
        catalog_text(EN, "mcp_tool").map_err(|err| err.code().to_string())?,
        catalog_text(EN, "mcp_propose").map_err(|err| err.code().to_string())?,
    ))
}

fn open_session() -> Result<Session, String> {
    let path = memory_path()?;
    Session::open(&path, EN, JA, VERSION).map_err(|err| open_code(&err))
}

fn open_code(err: &umi::Error) -> String {
    match err.detail() {
        // These need their own sentence in the window, not "could not unlock".
        "in_use" | "old_wrap" | "key_file_missing" => err.detail().to_string(),
        _ => err.code().to_string(),
    }
}

fn memory_path() -> Result<PathBuf, String> {
    let path = if let Some(path) = std::env::var_os("UMI_MEMORY_FILE") {
        if !path.is_empty() {
            PathBuf::from(path)
        } else {
            default_memory_path()?
        }
    } else {
        default_memory_path()?
    };
    absolute_memory_path(&path).map_err(|err| err.code().to_string())
}

/// The folder that holds the memory file when `UMI_MEMORY_FILE` is unset.
///
/// Windows uses the local app data folder. macOS uses
/// `~/Library/Application Support`. Linux uses `$XDG_DATA_HOME`, or
/// `$HOME/.local/share` when that is unset.
fn default_memory_path() -> Result<PathBuf, String> {
    #[cfg(target_os = "windows")]
    {
        let Some(base) = std::env::var_os("LOCALAPPDATA") else {
            return Err("no_data_dir".to_string());
        };
        Ok(memory_file(std::path::Path::new(&base)))
    }
    #[cfg(target_os = "macos")]
    {
        let Some(home) = std::env::var_os("HOME").filter(|home| !home.is_empty()) else {
            return Err("no_data_dir".to_string());
        };
        let base = PathBuf::from(home)
            .join("Library")
            .join("Application Support");
        Ok(memory_file(&base))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|home| !home.is_empty())
                    .map(|home| PathBuf::from(home).join(".local").join("share"))
            })
            .ok_or_else(|| "no_data_dir".to_string())?;
        Ok(memory_file(&base))
    }
}

fn lock(state: &AppState) -> std::sync::MutexGuard<'_, Boot> {
    state
        .inner
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
}

/// The version this build was compiled as. The window shows it in a corner.
#[tauri::command]
fn build_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
fn snapshot(state: tauri::State<'_, AppState>) -> String {
    let boot = lock(state.inner());
    match &*boot {
        Boot::Ready(session) => session.snapshot_json().unwrap_or_else(|err| {
            Session::failure_json(EN, JA, err.code()).unwrap_or_else(|_| bare_error(err.code()))
        }),
        Boot::Failed(code) => {
            Session::failure_json(EN, JA, code).unwrap_or_else(|_| bare_error(code))
        }
    }
}

#[tauri::command]
fn add_item(state: tauri::State<'_, AppState>, tag: String, body: String) -> String {
    let mut boot = lock(state.inner());
    match &mut *boot {
        Boot::Ready(session) => session.add_json(&tag, &body),
        Boot::Failed(code) => failed_page(code),
    }
}

#[tauri::command]
fn suggest_addition(state: tauri::State<'_, AppState>, tag: String, body: String) -> String {
    let mut boot = lock(state.inner());
    match &mut *boot {
        Boot::Ready(session) => session.suggest_json(&tag, &body),
        Boot::Failed(code) => failed_page(code),
    }
}

#[tauri::command]
fn propose_with_grant(
    state: tauri::State<'_, AppState>,
    token: String,
    tag: String,
    body: String,
) -> String {
    let mut boot = lock(state.inner());
    match &mut *boot {
        Boot::Ready(session) => session.propose_json(&token, &tag, &body),
        Boot::Failed(code) => failed_page(code),
    }
}

#[tauri::command]
fn approve_suggestion(state: tauri::State<'_, AppState>, id: i64) -> String {
    let mut boot = lock(state.inner());
    match &mut *boot {
        Boot::Ready(session) => session.approve_json(id),
        Boot::Failed(code) => failed_page(code),
    }
}

#[tauri::command]
fn reject_suggestion(state: tauri::State<'_, AppState>, id: i64) -> String {
    let mut boot = lock(state.inner());
    match &mut *boot {
        Boot::Ready(session) => session.reject_json(id),
        Boot::Failed(code) => failed_page(code),
    }
}

#[tauri::command]
fn edit_item(state: tauri::State<'_, AppState>, id: i64, tag: String, body: String) -> String {
    let mut boot = lock(state.inner());
    match &mut *boot {
        Boot::Ready(session) => session.edit_json(id, &tag, &body),
        Boot::Failed(code) => failed_page(code),
    }
}

#[tauri::command]
fn delete_item(state: tauri::State<'_, AppState>, id: i64) -> String {
    let mut boot = lock(state.inner());
    match &mut *boot {
        Boot::Ready(session) => session.delete_json(id),
        Boot::Failed(code) => failed_page(code),
    }
}

#[tauri::command]
fn delete_all(state: tauri::State<'_, AppState>) -> String {
    let mut boot = lock(state.inner());
    match &mut *boot {
        Boot::Ready(session) => session.delete_all_json(),
        Boot::Failed(code) => failed_page(code),
    }
}

#[tauri::command]
fn backup_memory(state: tauri::State<'_, AppState>) -> String {
    // Hold the same lock as the other commands, so no write can be in flight
    // while the two files are copied.
    let _boot = lock(state.inner());
    let path = match memory_path() {
        Ok(path) => path,
        Err(code) => return backup_failed(&code),
    };
    let root = match backups_root() {
        Ok(root) => root,
        Err(code) => return backup_failed(&code),
    };
    match umi::backup_memory(&path, &root) {
        Ok(backup) => backup_saved(&backup),
        Err(err) => backup_failed(backup_code(&err)),
    }
}

fn backups_root() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .ok_or_else(|| "no_data_dir".to_string())?;
    Ok(PathBuf::from(home).join("UMI backups"))
}

fn backup_code(err: &umi::Error) -> &str {
    match err.detail() {
        "backup_no_key" | "backup_no_memory" => err.detail(),
        _ => "backup_io",
    }
}

fn backup_saved(backup: &umi::Backup) -> String {
    let mut out = String::from("{\"ok\":true,\"folder\":");
    out.push_str(&json_string(&backup.folder.to_string_lossy()));
    out.push(',');
    out.push_str("\"memory\":");
    out.push_str(&json_string(&backup.memory.to_string_lossy()));
    out.push(',');
    out.push_str("\"key\":");
    match &backup.key {
        Some(path) => out.push_str(&json_string(&path.to_string_lossy())),
        None => out.push_str("null"),
    }
    out.push('}');
    out
}

fn backup_failed(code: &str) -> String {
    let mut out = String::from("{\"ok\":false,\"error\":");
    out.push_str(&json_string(code));
    out.push('}');
    out
}

fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[tauri::command]
fn export_all(state: tauri::State<'_, AppState>) -> String {
    let boot = lock(state.inner());
    match &*boot {
        Boot::Ready(session) => session.export_all_json(),
        Boot::Failed(code) => failed_page(code),
    }
}

#[tauri::command]
fn create_grant(
    state: tauri::State<'_, AppState>,
    name: String,
    scope: String,
    expiry: String,
) -> String {
    let mut boot = lock(state.inner());
    match &mut *boot {
        Boot::Ready(session) => session.create_grant_json(&name, &scope, &expiry),
        Boot::Failed(code) => failed_page(code),
    }
}

#[tauri::command]
fn revoke_grant(state: tauri::State<'_, AppState>, id: i64) -> String {
    let mut boot = lock(state.inner());
    match &mut *boot {
        Boot::Ready(session) => session.revoke_grant_json(id),
        Boot::Failed(code) => failed_page(code),
    }
}

#[tauri::command]
fn revoke_all_grants(state: tauri::State<'_, AppState>) -> String {
    let mut boot = lock(state.inner());
    match &mut *boot {
        Boot::Ready(session) => session.revoke_all_grants_json(),
        Boot::Failed(code) => failed_page(code),
    }
}

#[tauri::command]
fn read_grant(state: tauri::State<'_, AppState>, id: i64, kind: String) -> String {
    let mut boot = lock(state.inner());
    match &mut *boot {
        Boot::Ready(session) => session.read_grant_json(id, &kind),
        Boot::Failed(code) => failed_page(code),
    }
}

#[tauri::command]
fn make_pack(state: tauri::State<'_, AppState>, kind: String) -> String {
    let boot = lock(state.inner());
    match &*boot {
        Boot::Ready(session) => session.pack_json(&kind),
        Boot::Failed(code) => failed_page(code),
    }
}

#[tauri::command]
fn save_pack(state: tauri::State<'_, AppState>, kind: String) -> String {
    let boot = lock(state.inner());
    match &*boot {
        Boot::Ready(session) => session.write_pack_json(&kind),
        Boot::Failed(code) => failed_page(code),
    }
}

fn failed_page(code: &str) -> String {
    Session::failure_json(EN, JA, code).unwrap_or_else(|_| bare_error(code))
}

fn bare_error(code: &str) -> String {
    let mut out = String::from("{");
    out.push_str("\"ok\":false,\"error\":");
    out.push('"');
    out.push_str(code);
    out.push_str("\"}");
    out
}
