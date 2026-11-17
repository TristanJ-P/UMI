use std::fs;

use crate::scan::{self, Role};

#[test]
fn network_calls_stay_in_the_network_module() {
    let root = scan::repo_root();
    let allow = allowlist();
    let found = scan::scan_src_tree(&root, &allow).expect("src scan");
    assert!(
        found.forbidden_paths.is_empty(),
        "network path outside the network module: {:?}",
        found.forbidden_paths
    );

    let sample = r#"
        fn bad() {
            let _ = std::net::TcpStream::connect("203.0.113.5:9");
        }
    "#;
    let outside = scan::scan_source(sample, Role::Outside, &[]).unwrap();
    assert!(
        outside
            .forbidden_paths
            .iter()
            .any(|path| path.contains("std::net")),
        "{outside:?}"
    );
    assert!(
        outside
            .addresses
            .iter()
            .any(|addr| addr.contains("203.0.113.5")),
        "{outside:?}"
    );

    let hidden = r#"
        fn shown() {
            println!("Hello user");
        }
        #[cfg(test)]
        mod tests {
            fn hidden() {
                let _ = std::net::TcpStream::connect("203.0.113.5:9");
            }
        }
    "#;
    let skipped = scan::scan_source(hidden, Role::Outside, &[]).unwrap();
    assert!(
        skipped.forbidden_paths.is_empty(),
        "cfg(test) code is linted by Clippy, not this scan: {skipped:?}"
    );
    assert!(
        skipped
            .user_facing_literals
            .iter()
            .any(|text| text == "Hello user"),
        "{skipped:?}"
    );

    let cargo = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(cargo.contains("unsafe_code = \"forbid\""));
    assert!(cargo.contains("disallowed_methods = \"deny\""));
    assert!(cargo.contains("disallowed_types = \"deny\""));
    assert!(
        forbidden_dependency_names(&cargo).is_empty(),
        "network crate in Cargo.toml"
    );
    let planted = "[dependencies]\nreqwest = \"1\"\n";
    assert_eq!(
        forbidden_dependency_names(planted),
        vec!["reqwest".to_string()]
    );

    let lib = fs::read_to_string(root.join("src/lib.rs")).unwrap();
    assert!(lib.contains("forbid(unsafe_code)"));

    let clippy = fs::read_to_string(root.join("clippy.toml")).unwrap();
    for path in [
        "std::net::TcpStream::connect",
        "std::net::TcpStream::connect_timeout",
        "std::net::TcpListener::bind",
        "std::net::UdpSocket::bind",
        "std::net::TcpStream",
        "std::net::TcpListener",
        "std::net::UdpSocket",
    ] {
        assert!(clippy.contains(path), "clippy.toml missing {path}");
    }

    let allow_methods = format!("allow(clippy::{}methods)", "disallowed_");
    let allow_types = format!("allow(clippy::{}types)", "disallowed_");
    let mut allow_files = Vec::new();
    for (path, text) in rust_texts(&root) {
        if text.contains(&allow_methods) || text.contains(&allow_types) {
            allow_files.push(path);
        }
    }
    assert_eq!(
        allow_files,
        vec![root.join("src/network/mod.rs")],
        "the network lint allow must live only in the network module"
    );

    let workflow = fs::read_to_string(root.join(".github/workflows/ci.yml")).unwrap();
    assert!(workflow.contains("scripts/test-offline.sh"));
    assert!(workflow.contains("cargo clippy"));
    assert!(workflow.contains("cargo fmt"));
    assert!(
        workflow.contains("windows-latest"),
        "CI must run on Windows as well as Linux"
    );
    assert!(
        workflow.contains("umi-seal/Cargo.toml"),
        "CI must build the encryption crate on its own"
    );
    assert!(
        workflow.contains("working-directory: window"),
        "CI must build the window crate"
    );
    let probe = fs::read_to_string(root.join("src/network/mod.rs")).unwrap();
    assert!(
        probe.contains("not proven on this OS"),
        "Windows must say the network-blocked probe is not proven on this OS"
    );
    assert!(
        probe.contains("cfg!(windows)"),
        "Windows must skip the Linux-only network-blocked probe"
    );
    let script = fs::read_to_string(root.join("scripts/test-offline.sh")).unwrap();
    assert!(script.contains("unshare"));
    assert!(script.contains("--net"));
    assert!(script.contains("UMI_NET_ISOLATION=1"));
    assert!(script.contains("UMI_PROBE_PORT"));
}

#[test]
fn outbound_addresses_match_the_allowlist() {
    let root = scan::repo_root();
    let text = fs::read_to_string(root.join("src/network/allowlist.txt")).unwrap();
    let allow = scan::allowlist_entries(&text);
    assert!(
        allow.is_empty(),
        "no outbound call is turned on. If the user turns one on, update this test in that same change and say why in docs/PROJECT_LOG.md. Found: {allow:?}"
    );
    assert!(
        scan::allowlist_entries("# https://example.com\n\n").is_empty(),
        "comments are not approvals"
    );

    let found = scan::scan_src_tree(&root, &allow).unwrap();
    assert!(
        found.addresses.is_empty(),
        "address literal outside the allowlist: {:?}",
        found.addresses
    );
    assert!(
        found.unspecified.is_empty(),
        "unspecified bind in product code: {:?}",
        found.unspecified
    );

    let url = "fn call() { let _ = \"https://example.com/a\"; }\n";
    let blocked = scan::scan_source(url, Role::Network, &[]).unwrap();
    assert!(
        blocked
            .addresses
            .iter()
            .any(|addr| addr == "https://example.com/a"),
        "{blocked:?}"
    );
    let listed = vec!["https://example.com/a".to_string()];
    let allowed = scan::scan_source(url, Role::Network, &listed).unwrap();
    assert!(allowed.addresses.is_empty(), "{allowed:?}");

    let outside = scan::scan_source(url, Role::Outside, &listed).unwrap();
    assert!(
        !outside.addresses.is_empty(),
        "an allowlisted address still does not belong outside the network module: {outside:?}"
    );

    let any_bind = "fn bind() { let _ = \"0.0.0.0\"; }\n";
    let unspecified = scan::scan_source(any_bind, Role::Network, &["0.0.0.0".to_string()]).unwrap();
    assert!(
        unspecified.unspecified.iter().any(|addr| addr == "0.0.0.0"),
        "{unspecified:?}"
    );

    let constant = "fn bind() { let _ = std::net::Ipv4Addr::UNSPECIFIED; }\n";
    let constant_found = scan::scan_source(constant, Role::Network, &[]).unwrap();
    assert!(
        constant_found
            .unspecified
            .iter()
            .any(|item| item.contains("UNSPECIFIED")),
        "{constant_found:?}"
    );

    let zeros = "fn bind() { let _ = std::net::Ipv4Addr::new(0, 0, 0, 0); }\n";
    let zeros_found = scan::scan_source(zeros, Role::Network, &[]).unwrap();
    assert!(
        zeros_found
            .unspecified
            .iter()
            .any(|item| item.contains("new")),
        "{zeros_found:?}"
    );

    let comment = "fn note() { let _ = 1; /* https://example.com/a and 203.0.113.9 */ }\n";
    let comment_found = scan::scan_source(comment, Role::Outside, &[]).unwrap();
    assert!(comment_found.addresses.is_empty(), "{comment_found:?}");
    assert!(comment_found.unspecified.is_empty(), "{comment_found:?}");
}

fn allowlist() -> Vec<String> {
    let path = scan::repo_root().join("src/network/allowlist.txt");
    scan::allowlist_entries(&fs::read_to_string(path).unwrap())
}

fn forbidden_dependency_names(toml: &str) -> Vec<String> {
    const NAMES: &[&str] = &[
        "reqwest",
        "hyper",
        "hyper-util",
        "hyper-rustls",
        "ureq",
        "isahc",
        "attohttpc",
        "surf",
        "tungstenite",
        "tokio-tungstenite",
        "h2",
        "quinn",
        "rustls",
        "native-tls",
        "tokio-rustls",
        "hickory-dns",
        "hickory-resolver",
        "trust-dns-resolver",
        "async-std",
        "tokio",
        "curl",
        "curl-sys",
        "socket2",
        "mio",
    ];
    let mut in_deps = false;
    let mut found = Vec::new();
    for line in toml.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_deps = trimmed.contains("dependencies");
            continue;
        }
        if !in_deps || trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let key = trimmed.split('=').next().unwrap_or("").trim();
        if NAMES.contains(&key) {
            found.push(key.to_string());
        }
    }
    found
}

fn rust_texts(root: &std::path::Path) -> Vec<(std::path::PathBuf, String)> {
    let mut files = Vec::new();
    walk(root, &mut files);
    files
}

fn walk(dir: &std::path::Path, out: &mut Vec<(std::path::PathBuf, String)>) {
    let entries = fs::read_dir(dir).unwrap();
    for entry in entries {
        let entry = entry.unwrap();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == ".git" || name == "target" {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            walk(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            let text = fs::read_to_string(&path).unwrap();
            out.push((path, text));
        }
    }
}
