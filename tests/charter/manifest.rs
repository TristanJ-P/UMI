use std::fs;
use std::path::Path;

use crate::scan;

#[derive(Debug, Default)]
pub struct Check {
    pub id: String,
    pub status: String,
    pub test: String,
    pub summary: String,
}

pub fn assert_placeholder(id: &str) {
    let checks = load_checks();
    let check = checks
        .iter()
        .find(|check| check.id == id)
        .unwrap_or_else(|| panic!("missing check {id}"));
    assert_eq!(
        check.status, "placeholder",
        "PLACEHOLDER {id} is marked real, but this test does not prove the rule. Replace the test with one that proves it, then mark the check real."
    );
    assert!(!check.summary.trim().is_empty());
}

#[test]
fn charter_checks_are_listed() {
    let root = scan::repo_root();
    let checks = load_checks();
    let doc = fs::read_to_string(root.join("docs/CHECKS.md")).unwrap();
    let files = rust_files(&root);

    assert_eq!(
        checks.len(),
        REQUIRED.len(),
        "the check list gained or lost an entry"
    );
    for (id, status) in REQUIRED {
        let check = checks
            .iter()
            .find(|check| check.id == *id)
            .unwrap_or_else(|| panic!("missing check {id}"));
        assert_eq!(check.status, *status, "{id}");
        assert!(!check.summary.trim().is_empty(), "{id}");
        assert!(!check.test.trim().is_empty(), "{id}");

        let marker = format!("## {id}\n");
        let start = doc
            .find(&marker)
            .unwrap_or_else(|| panic!("docs/CHECKS.md has no section {id}"));
        let rest = &doc[start + marker.len()..];
        let end = rest.find("\n## ").unwrap_or(rest.len());
        let section = &rest[..end];
        assert!(
            section.contains(&format!("Status: {status}")),
            "docs/CHECKS.md section {id} should say Status: {status}"
        );

        let (path, region) = function_region_in(&files, &check.test);
        if *status == "placeholder" {
            let call = format!("assert_placeholder(\"{id}\")");
            assert!(
                region.contains(&call),
                "{} in {} does not call {call}",
                check.test,
                path.display()
            );
            let source = files
                .iter()
                .find(|(file, _)| file == &path)
                .unwrap()
                .1
                .as_str();
            let idx = source.find(&format!("fn {}(", check.test)).unwrap();
            let prefix = &source[idx.saturating_sub(220)..idx];
            assert!(
                prefix.contains("PLACEHOLDER"),
                "{} is not marked PLACEHOLDER",
                check.test
            );
            assert!(
                !prefix.contains("#[ignore]"),
                "{} is ignored, so the gap can hide",
                check.test
            );
        } else {
            assert!(
                region.contains("assert"),
                "real check {} has no assertion",
                check.test
            );
            assert!(
                !region.contains("assert_placeholder("),
                "real check {} still calls assert_placeholder",
                check.test
            );
        }
    }
}

#[test]
fn principle_sentences_match() {
    let root = scan::repo_root();
    let principle_files = [
        root.join("AGENTS.md"),
        root.join("docs/PRINCIPLES.md"),
        root.join(".cursor/rules/core-principles.mdc"),
    ];
    let sentences = [
        "Memory is stored only on the user's device.",
        "Revoking takes effect on the very next read.",
        "AIs can't write to memory directly.",
        "There is a \"revoke all\" button.",
        "Everything reaches the free tier within 30 days, with no credits or usage limits.",
        "Use native tools for build, run and tests.",
        "Every user-facing string comes in English and Japanese, and the Japanese is marked for a native speaker to check.",
        "Cloud agents never use or ask for Tristan's real memory, and nothing real is committed.",
        "Only Tristan's own words can change them.",
    ];
    let titles = [
        "No cloud servers for memory",
        "Revocable by the user at any time",
        "The user approves every write",
        "Everything is visible",
        "Free for everyone",
        "Native, no Docker",
        "Honest copy",
        "Fake data only in cloud agents and the repo",
    ];
    for path in &principle_files {
        let text =
            fs::read_to_string(path).unwrap_or_else(|_| panic!("missing {}", path.display()));
        for sentence in sentences {
            assert!(
                text.contains(sentence),
                "{} is missing a principle sentence: {sentence}",
                path.display()
            );
        }
        for title in titles {
            assert!(
                text.contains(title),
                "{} is missing a principle title: {title}",
                path.display()
            );
        }
    }

    let work_files = [
        root.join("AGENTS.md"),
        root.join(".cursor/rules/how-we-work.mdc"),
    ];
    let work_sentences = [
        "Never merge, force-push, rebase or delete anything without Tristan's own words.",
        "An agent's approval never counts.",
        "Read docs/PRINCIPLES.md and docs/PROJECT_LOG.md before every task.",
    ];
    for path in &work_files {
        let text = fs::read_to_string(path).unwrap();
        for sentence in work_sentences {
            assert!(
                text.contains(sentence),
                "{} is missing: {sentence}",
                path.display()
            );
        }
    }
}

const REQUIRED: &[(&str, &str)] = &[
    ("network-outside-module", "real"),
    ("approved-addresses", "real"),
    ("tests-network-blocked", "real"),
    ("japanese-strings", "real"),
    ("secrets-not-in-git", "real"),
    ("grant-expiry", "placeholder"),
    ("grant-revoke", "placeholder"),
    ("scope-no-leak", "placeholder"),
    ("bind-loopback", "placeholder"),
    ("origin-check", "placeholder"),
    ("token-on-every-request", "placeholder"),
    ("ai-write-approval", "placeholder"),
    ("token-hash", "placeholder"),
    ("read-log", "placeholder"),
    ("pack-format", "placeholder"),
    ("mcp-inspector", "placeholder"),
];

fn load_checks() -> Vec<Check> {
    let path = scan::repo_root().join("ci/checks.toml");
    let text =
        fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    parse_checks(&text).unwrap_or_else(|err| panic!("checks file: {err}"))
}

fn parse_checks(text: &str) -> Result<Vec<Check>, String> {
    let mut checks = Vec::new();
    let mut current: Option<Check> = None;
    for (number, raw) in text.lines().enumerate() {
        let line_no = number + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "[[check]]" {
            if let Some(check) = current.take() {
                checks.push(finish(check)?);
            }
            current = Some(Check::default());
            continue;
        }
        let Some(check) = current.as_mut() else {
            return Err(format!("line {line_no} is outside a check"));
        };
        let (key, value) = split_kv(line).map_err(|err| format!("line {line_no}: {err}"))?;
        match key {
            "id" => check.id = value,
            "status" => check.status = value,
            "test" => check.test = value,
            "summary" => check.summary = value,
            other => return Err(format!("line {line_no}: unknown field {other}")),
        }
    }
    if let Some(check) = current.take() {
        checks.push(finish(check)?);
    }
    if checks.is_empty() {
        return Err("no checks listed".into());
    }
    Ok(checks)
}

fn finish(check: Check) -> Result<Check, String> {
    if check.id.is_empty()
        || check.status.is_empty()
        || check.test.is_empty()
        || check.summary.is_empty()
    {
        return Err(format!("incomplete check {}", check.id));
    }
    if check.status != "real" && check.status != "placeholder" {
        return Err(format!("{} has status {}", check.id, check.status));
    }
    Ok(check)
}

fn split_kv(line: &str) -> Result<(&str, String), String> {
    let Some((key, rest)) = line.split_once('=') else {
        return Err("expected key = \"value\"".into());
    };
    let key = key.trim();
    let rest = rest.trim();
    if rest.len() < 2 || !rest.starts_with('"') || !rest.ends_with('"') {
        return Err("expected a quoted value".into());
    }
    let value = &rest[1..rest.len() - 1];
    if value.contains('"') || value.contains('\\') {
        return Err("quotes and backslashes are not allowed in check values".into());
    }
    Ok((key, value.to_string()))
}

fn function_region_in(
    files: &[(std::path::PathBuf, String)],
    name: &str,
) -> (std::path::PathBuf, String) {
    let mut found = Vec::new();
    for (path, text) in files {
        if text.contains(&format!("fn {name}(")) {
            let region = scan::function_region(text, name).unwrap_or_else(|err| panic!("{err}"));
            found.push((path.clone(), region.to_string()));
        }
    }
    assert_eq!(found.len(), 1, "function {name} should appear once");
    found.pop().unwrap()
}

fn rust_files(root: &Path) -> Vec<(std::path::PathBuf, String)> {
    let mut files = Vec::new();
    walk(root, &mut files);
    files
}

fn walk(dir: &Path, out: &mut Vec<(std::path::PathBuf, String)>) {
    for entry in fs::read_dir(dir).unwrap() {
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
            out.push((path.clone(), fs::read_to_string(&path).unwrap()));
        }
    }
}
