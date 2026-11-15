use std::fs;
use std::path::Path;

use crate::scan;

#[test]
fn secrets_stay_out_of_git() {
    let root = scan::repo_root();
    let ignore = fs::read_to_string(root.join(".gitignore")).unwrap();
    for line in [".env", ".env.*", "/target"] {
        assert!(
            ignore.lines().any(|item| item.trim() == line),
            ".gitignore is missing {line}"
        );
    }

    let mut bad = Vec::new();
    walk(&root, &needles(), &mut bad);
    assert!(bad.is_empty(), "possible secret in the tree: {bad:?}");

    let sample = format!("token {}", needles()[0]);
    let mut planted = Vec::new();
    if let Some(hit) = first_hit(&sample, &needles()) {
        planted.push(hit);
    }
    assert_eq!(
        planted.len(),
        1,
        "the secret scan did not notice a planted hit"
    );
}

fn needles() -> Vec<String> {
    vec![
        ["BEGIN ", "PRIVATE KEY"].concat(),
        ["BEGIN ", "RSA PRIVATE KEY"].concat(),
        ["BEGIN ", "OPENSSH PRIVATE KEY"].concat(),
        ["x-access-", "token:"].concat(),
        ["gh", "p_"].concat(),
        ["github_", "pat_"].concat(),
        ["AK", "IA"].concat(),
    ]
}

fn walk(dir: &Path, needles: &[String], bad: &mut Vec<String>) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) => {
            bad.push(format!("could not read {}: {err}", dir.display()));
            return;
        }
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(err) => {
                bad.push(format!("could not read a file name: {err}"));
                continue;
            }
        };
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == ".git" || name == "target" {
            continue;
        }
        // The window build writes a generated icon here. The folder is gitignored.
        if name == "icons" && dir.file_name().and_then(|part| part.to_str()) == Some("window") {
            continue;
        }
        if name == ".env" || name.starts_with(".env.") {
            bad.push(format!("env file in the tree: {}", entry.path().display()));
        }
        let path = entry.path();
        if path.is_dir() {
            walk(&path, needles, bad);
            continue;
        }
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) => {
                bad.push(format!("could not read {}: {err}", path.display()));
                continue;
            }
        };
        let Ok(text) = String::from_utf8(bytes) else {
            bad.push(format!("file is not UTF-8: {}", path.display()));
            continue;
        };
        if let Some(hit) = first_hit(&text, needles) {
            bad.push(format!("{} contains {hit}", path.display()));
        }
    }
}

fn first_hit(text: &str, needles: &[String]) -> Option<String> {
    needles
        .iter()
        .find(|needle| text.contains(needle.as_str()))
        .cloned()
}
