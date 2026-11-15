//! Read Rust source for the charter checks.
//!
//! Clippy is the lint. This scan is the backup for address literals, crates
//! Clippy cannot name until they are dependencies, and user-facing sentences.

use std::fs;
use std::path::{Path, PathBuf};

use syn::visit::Visit;
use syn::{Expr, ExprCall, Item, Lit};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Outside,
    Network,
}

#[derive(Debug, Default)]
pub struct Findings {
    pub user_facing_literals: Vec<String>,
    pub addresses: Vec<String>,
    pub forbidden_paths: Vec<String>,
    pub unspecified: Vec<String>,
}

impl Findings {
    fn merge(&mut self, other: Findings) {
        self.user_facing_literals.extend(other.user_facing_literals);
        self.addresses.extend(other.addresses);
        self.forbidden_paths.extend(other.forbidden_paths);
        self.unspecified.extend(other.unspecified);
    }
}

const FORBIDDEN_PREFIXES: &[&str] = &[
    "std::net",
    "tokio::net",
    "async_std::net",
    "reqwest",
    "hyper",
    "ureq",
    "isahc",
    "attohttpc",
    "tungstenite",
    "tokio_tungstenite",
    "quinn",
    "hickory_resolver",
    "hickory_dns",
    "socket2",
    "mio",
    "curl",
];

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn allowlist_entries(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_string)
        .collect()
}

pub fn scan_src_tree(root: &Path, allow: &[String]) -> Result<Findings, String> {
    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files)?;
    let mut all = Findings::default();
    for path in files {
        let src = fs::read_to_string(&path)
            .map_err(|err| format!("could not read {}: {err}", path.display()))?;
        let role = if is_network_module(&path) {
            Role::Network
        } else {
            Role::Outside
        };
        let found =
            scan_source(&src, role, allow).map_err(|err| format!("{}: {err}", path.display()))?;
        all.merge(found);
    }
    Ok(all)
}

pub fn scan_source(src: &str, role: Role, allow: &[String]) -> Result<Findings, String> {
    let file = syn::parse_file(src).map_err(|err| format!("Rust did not parse: {err}"))?;
    let mut scanner = Scanner {
        role,
        allow,
        findings: Findings::default(),
    };
    for item in &file.items {
        scanner.visit_item(item);
    }
    Ok(scanner.findings)
}

pub fn function_region<'a>(src: &'a str, name: &str) -> Result<&'a str, String> {
    let needle = format!("fn {name}(");
    let start = src
        .find(&needle)
        .ok_or_else(|| format!("missing function {name}"))?;
    if src[start + needle.len()..].contains(&needle) {
        return Err(format!("function {name} appears twice"));
    }
    let after = start + needle.len();
    let rel = src[after..]
        .find('{')
        .ok_or_else(|| format!("function {name} has no body"))?;
    let open = after + rel;
    let close = brace_end(src, open)?;
    Ok(&src[start..=close])
}

struct Scanner<'a> {
    role: Role,
    allow: &'a [String],
    findings: Findings,
}

impl<'ast> Visit<'ast> for Scanner<'_> {
    fn visit_item(&mut self, item: &'ast Item) {
        if is_cfg_test(item_attrs(item)) {
            return;
        }
        syn::visit::visit_item(self, item);
    }

    fn visit_attribute(&mut self, _attr: &'ast syn::Attribute) {}

    fn visit_lit(&mut self, lit: &'ast Lit) {
        if let Lit::Str(text) = lit {
            consider_literal(&text.value(), self.role, self.allow, &mut self.findings);
        }
        syn::visit::visit_lit(self, lit);
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        let rendered = render_path(path);
        if self.role == Role::Outside && path_is_forbidden(&rendered) {
            self.findings.forbidden_paths.push(rendered.clone());
        }
        if rendered == "Ipv4Addr::UNSPECIFIED" || rendered.ends_with("::Ipv4Addr::UNSPECIFIED") {
            self.findings
                .unspecified
                .push("Ipv4Addr::UNSPECIFIED".into());
        }
        syn::visit::visit_path(self, path);
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if is_unspecified_ipv4_new(call) {
            self.findings
                .unspecified
                .push("Ipv4Addr::new(0, 0, 0, 0)".into());
        }
        syn::visit::visit_expr_call(self, call);
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        consider_macro_blob(
            &mac.tokens.to_string(),
            self.role,
            self.allow,
            &mut self.findings,
        );
        syn::visit::visit_macro(self, mac);
    }
}

fn consider_macro_blob(blob: &str, role: Role, allow: &[String], findings: &mut Findings) {
    if let Ok(literals) = string_literals(blob) {
        for literal in literals {
            consider_literal(&literal, role, allow, findings);
        }
    }
    let flat: String = blob.chars().filter(|ch| !ch.is_whitespace()).collect();
    if flat.contains("Ipv4Addr::UNSPECIFIED") {
        findings.unspecified.push("Ipv4Addr::UNSPECIFIED".into());
    }
    if flat.contains("Ipv4Addr::new(0,0,0,0)") {
        findings
            .unspecified
            .push("Ipv4Addr::new(0, 0, 0, 0)".into());
    }
    if role == Role::Outside {
        for prefix in FORBIDDEN_PREFIXES {
            let marker = format!("{prefix}::");
            if flat.contains(marker.as_str()) || flat.contains(&format!("use{prefix};")) {
                findings.forbidden_paths.push((*prefix).to_string());
            }
        }
    }
}

fn consider_literal(text: &str, role: Role, allow: &[String], findings: &mut Findings) {
    if is_user_facing(text) {
        findings.user_facing_literals.push(text.to_string());
    }
    for addr in find_addresses(text) {
        if unspecified_ip(&addr) {
            findings.unspecified.push(addr);
            continue;
        }
        let allowed = role == Role::Network && allow.iter().any(|entry| entry == &addr);
        if !allowed {
            findings.addresses.push(addr);
        }
    }
}

fn is_user_facing(text: &str) -> bool {
    if text.chars().any(is_kana_or_cjk) {
        return true;
    }
    let has_letter = text.chars().any(char::is_alphabetic);
    if !has_letter {
        return false;
    }
    text.chars().any(|ch| {
        ch.is_whitespace()
            || ch.is_uppercase()
            || matches!(ch, '.' | '!' | '?' | ',' | ':' | ';' | '…')
    })
}

fn is_kana_or_cjk(ch: char) -> bool {
    matches!(
        ch,
        '\u{3040}'..='\u{30FF}'
            | '\u{31F0}'..='\u{31FF}'
            | '\u{3400}'..='\u{9FFF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FF66}'..='\u{FF9D}'
    )
}

fn find_addresses(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    found.extend(find_urls(text));
    found.extend(find_ipv4(text));
    found
}

fn find_urls(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    let schemes = ["https://", "http://", "wss://", "ws://"];
    let mut found = Vec::new();
    for scheme in schemes {
        let mut start = 0;
        while let Some(rel) = lower[start..].find(scheme) {
            let abs = start + rel;
            let rest = &text[abs..];
            let end = rest
                .find(|ch: char| ch.is_whitespace() || matches!(ch, '"' | '\'' | '<' | '>'))
                .unwrap_or(rest.len());
            let mut url = rest[..end].to_string();
            while matches!(url.chars().last(), Some('.' | ',' | ')' | ']' | ';' | ':')) {
                url.pop();
            }
            if url.len() > scheme.len() {
                found.push(url);
            }
            start = abs + scheme.len();
        }
    }
    found
}

fn find_ipv4(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        if i > 0 && (bytes[i - 1].is_ascii_digit() || bytes[i - 1] == b'.') {
            i += 1;
            continue;
        }
        if let Some((addr, next)) = parse_ipv4_at(text, i) {
            found.push(addr);
            i = next;
        } else {
            i += 1;
        }
    }
    found
}

fn parse_ipv4_at(text: &str, start: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    let mut i = start;
    let mut octets = Vec::new();
    for part in 0..4 {
        if part > 0 {
            if bytes.get(i) != Some(&b'.') {
                return None;
            }
            i += 1;
        }
        let part_start = i;
        if bytes.get(i).map(|b| b.is_ascii_digit()) != Some(true) {
            return None;
        }
        while bytes.get(i).map(|b| b.is_ascii_digit()) == Some(true) {
            i += 1;
        }
        let token = &text[part_start..i];
        if token.len() > 3 {
            return None;
        }
        let value: u16 = token.parse().ok()?;
        if value > 255 {
            return None;
        }
        octets.push(value);
    }
    if bytes.get(i).map(|b| b.is_ascii_digit() || *b == b'.') == Some(true) {
        return None;
    }
    if octets.len() != 4 {
        return None;
    }
    Some((text[start..i].to_string(), i))
}

fn unspecified_ip(addr: &str) -> bool {
    let parts: Vec<_> = addr.split('.').collect();
    parts.len() == 4
        && parts.iter().all(|part| {
            !part.is_empty()
                && part.chars().all(|ch| ch.is_ascii_digit())
                && part.parse::<u16>() == Ok(0)
        })
}

fn path_is_forbidden(path: &str) -> bool {
    FORBIDDEN_PREFIXES
        .iter()
        .any(|prefix| path == *prefix || path.starts_with(&format!("{prefix}::")))
}

fn render_path(path: &syn::Path) -> String {
    path.segments
        .iter()
        .map(|seg| seg.ident.to_string())
        .collect::<Vec<_>>()
        .join("::")
}

fn is_unspecified_ipv4_new(call: &ExprCall) -> bool {
    let Expr::Path(path) = &*call.func else {
        return false;
    };
    let rendered = render_path(&path.path);
    if !(rendered == "Ipv4Addr::new" || rendered.ends_with("::Ipv4Addr::new")) {
        return false;
    }
    if call.args.len() != 4 {
        return false;
    }
    call.args.iter().all(is_zero_int)
}

fn is_zero_int(expr: &Expr) -> bool {
    let Expr::Lit(lit) = expr else {
        return false;
    };
    let Lit::Int(value) = &lit.lit else {
        return false;
    };
    value.base10_digits() == "0"
}

fn is_cfg_test(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| {
        if !attr.meta.path().is_ident("cfg") {
            return false;
        }
        match &attr.meta {
            syn::Meta::List(list) => list.tokens.to_string().replace(' ', "") == "test",
            _ => false,
        }
    })
}

fn item_attrs(item: &Item) -> &[syn::Attribute] {
    match item {
        Item::Const(item) => &item.attrs,
        Item::Enum(item) => &item.attrs,
        Item::ExternCrate(item) => &item.attrs,
        Item::Fn(item) => &item.attrs,
        Item::ForeignMod(item) => &item.attrs,
        Item::Impl(item) => &item.attrs,
        Item::Macro(item) => &item.attrs,
        Item::Mod(item) => &item.attrs,
        Item::Static(item) => &item.attrs,
        Item::Struct(item) => &item.attrs,
        Item::Trait(item) => &item.attrs,
        Item::TraitAlias(item) => &item.attrs,
        Item::Type(item) => &item.attrs,
        Item::Union(item) => &item.attrs,
        Item::Use(item) => &item.attrs,
        _ => &[],
    }
}

fn is_network_module(path: &Path) -> bool {
    let comps: Vec<_> = path.components().collect();
    comps
        .windows(2)
        .any(|pair| pair[0].as_os_str() == "src" && pair[1].as_os_str() == "network")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
    }
    let entries =
        fs::read_dir(dir).map_err(|err| format!("could not read {}: {err}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|err| format!("could not read a file name: {err}"))?;
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out)?;
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
    Ok(())
}

pub fn string_literals(src: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'/') {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i = skip_block_comment(src, i)?;
            continue;
        }
        if let Some(parsed) = read_string_at(src, i) {
            let (literal, next) = parsed?;
            out.push(literal);
            i = next;
            continue;
        }
        if bytes[i] == b'\'' {
            i = skip_char_or_lifetime(src, i)?;
            continue;
        }
        let ch = src[i..]
            .chars()
            .next()
            .ok_or_else(|| "source is not UTF-8".to_string())?;
        i += ch.len_utf8();
    }
    Ok(out)
}

pub fn brace_end(src: &str, open: usize) -> Result<usize, String> {
    if src.as_bytes().get(open) != Some(&b'{') {
        return Err("brace match did not start on an opening brace".into());
    }
    let bytes = src.as_bytes();
    let mut i = open + 1;
    let mut depth = 1;
    while i < bytes.len() {
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'/') {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i = skip_block_comment(src, i)?;
            continue;
        }
        if let Some(parsed) = read_string_at(src, i) {
            let (_, next) = parsed?;
            i = next;
            continue;
        }
        if bytes[i] == b'\'' {
            i = skip_char_or_lifetime(src, i)?;
            continue;
        }
        if bytes[i] == b'{' {
            depth += 1;
            i += 1;
            continue;
        }
        if bytes[i] == b'}' {
            depth -= 1;
            if depth == 0 {
                return Ok(i);
            }
            i += 1;
            continue;
        }
        let ch = src[i..]
            .chars()
            .next()
            .ok_or_else(|| "source is not UTF-8".to_string())?;
        i += ch.len_utf8();
    }
    Err("unbalanced brace".into())
}

fn skip_block_comment(src: &str, start: usize) -> Result<usize, String> {
    let bytes = src.as_bytes();
    let mut i = start + 2;
    let mut depth = 1;
    while i + 1 < bytes.len() {
        if bytes[i] == b'/' && bytes[i + 1] == b'*' {
            depth += 1;
            i += 2;
            continue;
        }
        if bytes[i] == b'*' && bytes[i + 1] == b'/' {
            depth -= 1;
            i += 2;
            if depth == 0 {
                return Ok(i);
            }
            continue;
        }
        i += 1;
    }
    Err("unclosed block comment".into())
}

fn read_string_at(src: &str, i: usize) -> Option<Result<(String, usize), String>> {
    let bytes = src.as_bytes();
    if i >= bytes.len() {
        return None;
    }
    let mut j = i;
    if bytes[j] == b'b' || bytes[j] == b'c' {
        let next = *bytes.get(j + 1)?;
        if next == b'"' || next == b'r' {
            j += 1;
        } else {
            return None;
        }
    }
    if bytes.get(j) == Some(&b'r') {
        let mut h = j + 1;
        let mut hashes = 0;
        while bytes.get(h) == Some(&b'#') {
            hashes += 1;
            h += 1;
        }
        if bytes.get(h) == Some(&b'"') {
            return Some(consume_raw(src, h, hashes));
        }
        return None;
    }
    if bytes.get(j) == Some(&b'"') {
        return Some(consume_quoted(src, j));
    }
    None
}

fn consume_quoted(src: &str, quote: usize) -> Result<(String, usize), String> {
    let bytes = src.as_bytes();
    let mut i = quote + 1;
    let mut out = String::new();
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            if i + 1 >= bytes.len() {
                return Err("unterminated string escape".into());
            }
            let escaped = bytes[i + 1];
            i += 2;
            match escaped {
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'\\' => out.push('\\'),
                b'\'' => out.push('\''),
                b'"' => out.push('"'),
                b'0' => out.push('\0'),
                b'\n' => {}
                other => out.push(other as char),
            }
            continue;
        }
        if bytes[i] == b'"' {
            return Ok((out, i + 1));
        }
        let ch = src[i..]
            .chars()
            .next()
            .ok_or_else(|| "source is not UTF-8".to_string())?;
        out.push(ch);
        i += ch.len_utf8();
    }
    Err("unterminated string".into())
}

fn consume_raw(src: &str, quote: usize, hashes: usize) -> Result<(String, usize), String> {
    let start = quote + 1;
    let closer = format!("\"{}", "#".repeat(hashes));
    match src[start..].find(&closer) {
        Some(rel) => Ok((
            src[start..start + rel].to_string(),
            start + rel + closer.len(),
        )),
        None => Err("unterminated raw string".into()),
    }
}

fn skip_char_or_lifetime(src: &str, i: usize) -> Result<usize, String> {
    let bytes = src.as_bytes();
    if bytes.get(i) != Some(&b'\'') {
        return Err("expected a character quote".into());
    }
    let mut k = i + 1;
    if k >= bytes.len() {
        return Err("truncated character literal".into());
    }
    if bytes[k] == b'\\' {
        k += 1;
        if k >= bytes.len() {
            return Err("truncated character escape".into());
        }
        if bytes[k] == b'x' {
            k += 3;
        } else if bytes[k] == b'u' {
            k += 1;
            if bytes.get(k) == Some(&b'{') {
                while k < bytes.len() && bytes[k] != b'}' {
                    k += 1;
                }
                k += 1;
            }
        } else {
            k += 1;
        }
        if bytes.get(k) != Some(&b'\'') {
            return Err("bad character literal".into());
        }
        return Ok(k + 1);
    }
    let ch = src[k..]
        .chars()
        .next()
        .ok_or_else(|| "source is not UTF-8".to_string())?;
    let after = k + ch.len_utf8();
    if bytes.get(after) == Some(&b'\'') {
        return Ok(after + 1);
    }
    let mut k = i + 1;
    if k < bytes.len() {
        let ch = src[k..]
            .chars()
            .next()
            .ok_or_else(|| "source is not UTF-8".to_string())?;
        if ch == '_' || ch.is_alphabetic() {
            k += ch.len_utf8();
            while k < bytes.len() {
                let ch = src[k..]
                    .chars()
                    .next()
                    .ok_or_else(|| "source is not UTF-8".to_string())?;
                if ch == '_' || ch.is_alphanumeric() {
                    k += ch.len_utf8();
                } else {
                    break;
                }
            }
        }
    }
    Ok(k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn string_extractor_skips_comments_and_keeps_escapes() {
        let src = r##"
            let a = "hello \"world\"";
            let b = r#"brace } here"#;
            // "not a string"
            /* "also no" */
            let c = 'x';
            let d = "こんにちは";
        "##;
        let literals = string_literals(src).unwrap();
        assert_eq!(
            literals,
            vec![
                "hello \"world\"".to_string(),
                "brace } here".to_string(),
                "こんにちは".to_string(),
            ]
        );
    }

    #[test]
    fn brace_match_ignores_a_brace_inside_a_string() {
        let src = "fn sample() { let s = \"}\"; assert!(true); }";
        let body = function_region(src, "sample").unwrap();
        assert!(body.contains("assert!(true)"), "{body}");
    }

    #[test]
    fn ipv4_and_url_extraction() {
        assert_eq!(
            find_ipv4("see 127.0.0.1 now"),
            vec!["127.0.0.1".to_string()]
        );
        assert!(find_ipv4("1.83.0").is_empty());
        assert!(find_ipv4("999.1.1.1").is_empty());
        assert!(unspecified_ip("0.0.0.0"));
        assert!(unspecified_ip("00.0.0.0"));
        assert_eq!(
            find_urls("go to https://example.com/a, then stop"),
            vec!["https://example.com/a".to_string()]
        );
    }
}
