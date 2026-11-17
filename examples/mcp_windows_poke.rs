//! Live Windows poke of `umi-window mcp` on stdio.
//!
//! Seeds a temp memory file, starts the window binary in mcp mode, calls
//! initialize / tools/list / read_pack, revokes the grant, and proves the next
//! read is refused. Local helper only. CI does not run it. MCP Inspector stays
//! a placeholder in `docs/CHECKS.md`.

#[cfg(not(windows))]
fn main() {
    eprintln!("mcp_windows_poke is for Windows only");
    std::process::exit(1);
}

#[cfg(windows)]
fn main() {
    use std::fs;
    use std::io::{BufRead, BufReader, Write};
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::time::{SystemTime, UNIX_EPOCH};

    let en = fs::read_to_string("i18n/en.json").unwrap();
    let ja = fs::read_to_string("i18n/ja.json").unwrap();
    let origin = umi::catalog_text(&en, "mcp_origin").unwrap();
    let temp = std::env::temp_dir().join(format!(
        "umi-mcp-poke-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&temp).unwrap();
    let db = temp.join("memory.sqlite");
    let mut session = umi::Session::open(&db, &en, &ja, env!("CARGO_PKG_VERSION")).unwrap();
    session.add("me", "ZZPOKESECRETZZ").unwrap();
    let (grant, token) = session.create_grant("Desk", "me", "never", 10).unwrap();
    drop(session);

    let exe = PathBuf::from("window/target/debug/umi-window.exe");
    assert!(
        exe.is_file(),
        "missing {} — build with: cd window && cargo build",
        exe.display()
    );

    let mut child = Command::new(&exe)
        .arg("mcp")
        .env("UMI_MEMORY_FILE", &db)
        .current_dir("window")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let mut stdin = child.stdin.take().unwrap();
    let stdout = BufReader::new(child.stdout.take().unwrap());
    let mut lines = stdout.lines();

    let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"poke","version":"0"}}}"#;
    writeln!(stdin, "{init}").unwrap();
    let init_out = lines.next().unwrap().unwrap();
    assert!(init_out.contains("2024-11-05"), "{init_out}");

    writeln!(
        stdin,
        "{}",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#
    )
    .unwrap();

    writeln!(
        stdin,
        "{}",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#
    )
    .unwrap();
    let listed = lines.next().unwrap().unwrap();
    assert!(listed.contains("read_pack"), "{listed}");
    assert!(listed.contains("propose_addition"), "{listed}");

    let read = format!(
        r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"read_pack","arguments":{{"origin":"{origin}","token":"{token}","pack":"me"}}}}}}"#
    );
    writeln!(stdin, "{read}").unwrap();
    let pack = lines.next().unwrap().unwrap();
    assert!(pack.contains("ZZPOKESECRETZZ"), "{pack}");
    assert!(pack.contains("\"isError\":false"), "{pack}");

    drop(stdin);
    let _ = child.kill();
    let _ = child.wait();

    let mut session = umi::Session::open(&db, &en, &ja, env!("CARGO_PKG_VERSION")).unwrap();
    session.revoke_grant(grant.id, 20).unwrap();
    drop(session);

    let mut child = Command::new(&exe)
        .arg("mcp")
        .env("UMI_MEMORY_FILE", &db)
        .current_dir("window")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let stdout = BufReader::new(child.stdout.take().unwrap());
    let mut lines = stdout.lines();
    writeln!(stdin, "{init}").unwrap();
    let _ = lines.next().unwrap().unwrap();
    let read2 = format!(
        r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{{"name":"read_pack","arguments":{{"origin":"{origin}","token":"{token}","pack":"me"}}}}}}"#
    );
    writeln!(stdin, "{read2}").unwrap();
    let refused = lines.next().unwrap().unwrap();
    assert!(refused.contains("revoked"), "{refused}");
    assert!(refused.contains("\"isError\":true"), "{refused}");
    assert!(!refused.contains("ZZPOKESECRETZZ"), "{refused}");
    drop(stdin);
    let _ = child.kill();
    let _ = child.wait();
    let _ = fs::remove_dir_all(&temp);
    println!("PASS windows mcp binary grant->read_pack->revoke->refuse");
    println!("origin={origin}");
}
