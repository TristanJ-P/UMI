//! Store and pack tests.
//!
//! The database file is created under the system temp directory.
//! It is not created in a home directory, and not under LOCALAPPDATA.
//! The sample person is made up.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use umi::{
    local_stamp_now, render_pack, render_pack_body, ErrorKind, Item, LocalStamp, PackKind, Phrases,
    Store, Tag,
};

const WARNING_EN: &str = "Anyone you paste this to can keep it. UMI cannot revoke a pasted pack.";
const WARNING_JA: &str =
    "貼り付けた相手は、その内容を手元に残せます。UMIは、貼り付け済みのパックを取り消せません。";

#[test]
fn store_sees_adds_edits_and_deletes_on_a_temp_file() {
    let temp = TempDb::new();
    let path = temp.db();
    assert_temp_only(&path);

    let mut store = Store::open(&path).expect("open");
    assert!(path.is_file());
    assert!(store.list().unwrap().is_empty());

    let me = store.add(Tag::Me, "Likes short answers.", 1).unwrap();
    let work = store.add(Tag::Work, "Makes paper boats.", 2).unwrap();
    assert_ne!(me.id, work.id);

    let listed = store.list().unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0], me);
    assert_eq!(listed[1], work);
    assert_eq!(store.get(me.id).unwrap().as_ref(), Some(&me));

    let edited = store
        .edit(me.id, Tag::Me, "Likes short answers still.", 4)
        .unwrap();
    assert_eq!(edited.body, "Likes short answers still.");
    assert_eq!(edited.updated_unix_ms, 4);
    let listed = store.list().unwrap();
    assert!(listed
        .iter()
        .all(|item| item.body != "Likes short answers."));
    assert_eq!(listed.iter().filter(|item| item.id == me.id).count(), 1);

    let moved = store
        .edit(me.id, Tag::Work, "Likes short answers still.", 5)
        .unwrap();
    assert_eq!(moved.tag, Tag::Work);
    let work_only: Vec<_> = store
        .list()
        .unwrap()
        .into_iter()
        .filter(|item| item.tag == Tag::Work)
        .collect();
    assert_eq!(work_only.len(), 2);

    store.delete(work.id).unwrap();
    assert!(store.get(work.id).unwrap().is_none());
    let listed = store.list().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, me.id);
    assert!(store.edit(work.id, Tag::Me, "gone", 6).is_err());
    assert_eq!(
        store.delete(work.id).unwrap_err().kind,
        ErrorKind::MissingItem
    );

    let phrases = load_phrases();
    let pack = render_pack(
        PackKind::Me,
        &store.list().unwrap(),
        &tokyo(),
        env!("CARGO_PKG_VERSION"),
        &phrases,
    )
    .unwrap();
    assert!(!pack.contains("Makes paper boats."));
    assert!(!pack.contains("Likes short answers still."));

    drop(store);
    let store = Store::open(&path).unwrap();
    assert_eq!(store.list().unwrap().len(), 1);
    drop(store);

    let bytes = fs::read(&path).unwrap();
    assert_eq!(&bytes[..8], b"UMIENC1\0");
    assert!(!bytes.starts_with(b"SQLite format 3\0"));
    assert!(!bytes
        .windows(b"Likes short answers still.".len())
        .any(|window| window == b"Likes short answers still."));
    assert!(!bytes
        .windows(b"Makes paper boats.".len())
        .any(|window| window == b"Makes paper boats."));
    let canon = path.canonicalize().unwrap();
    assert_temp_only(&canon);
}

#[test]
fn store_keeps_user_text_and_sorts_by_update_time() {
    let temp = TempDb::new();
    let mut store = Store::open(&temp.db()).unwrap();

    let evil = "'); drop table items; --";
    store.add(Tag::Me, evil, 1).unwrap();
    store.add(Tag::Work, "still here", 2).unwrap();
    assert_eq!(store.list().unwrap()[0].body, evil);
    assert_eq!(store.list().unwrap()[1].body, "still here");

    store.add(Tag::Me, "紙", 3).unwrap();
    assert_eq!(store.list().unwrap()[2].body, "紙");

    store.add(Tag::Me, "a\r\nb", 4).unwrap();
    assert_eq!(store.list().unwrap()[3].body, "a\r\nb");

    drop(store);
    let store = Store::open(&temp.db()).unwrap();
    assert_eq!(store.list().unwrap()[0].body, evil);
    drop(store);
    drop(temp);

    let temp = TempDb::new();
    let mut store = Store::open(&temp.db()).unwrap();
    let later = store.add(Tag::Me, "later", 10).unwrap();
    let earlier = store.add(Tag::Me, "earlier", 3).unwrap();
    let same_a = store.add(Tag::Work, "low id", 7).unwrap();
    let same_b = store.add(Tag::Work, "high id", 7).unwrap();
    assert!(same_a.id < same_b.id);
    let listed = store.list().unwrap();
    assert_eq!(
        listed.iter().map(|item| item.id).collect::<Vec<_>>(),
        vec![earlier.id, same_a.id, same_b.id, later.id]
    );

    let nested = temp.dir.join("nested").join("memory.sqlite");
    assert_temp_only(&nested);
    let nested_store = Store::open(&nested).unwrap();
    assert!(nested.is_file());
    drop(nested_store);
}

#[test]
fn three_packs_match_the_spec_on_a_fixed_clock() {
    let phrases = load_phrases();
    assert_eq!(phrases.warning_english(), WARNING_EN);
    assert_eq!(phrases.warning_japanese(), WARNING_JA);
    assert_ne!(phrases.warning_english(), phrases.warning_japanese());

    let root = repo_root();
    let en = fs::read_to_string(root.join("i18n/en.json")).unwrap();
    let ja = fs::read_to_string(root.join("i18n/ja.json")).unwrap();
    assert!(en.contains(WARNING_EN));
    assert!(ja.contains(WARNING_JA));
    assert!(!ja.contains("\"checked\""));
    assert_eq!(
        ja.matches("\"native_speaker_check\": \"pending\"").count(),
        ja.matches("\"text\":").count()
    );

    let temp = TempDb::new();
    let mut store = Store::open(&temp.db()).unwrap();
    store.add(Tag::Me, "Likes short answers.", 1).unwrap();
    store.add(Tag::Work, "Makes paper boats.", 2).unwrap();
    let items = store.list().unwrap();

    let version = env!("CARGO_PKG_VERSION");
    let me = render_pack(PackKind::Me, &items, &tokyo(), version, &phrases).unwrap();
    let work = render_pack(PackKind::Work, &items, &tokyo(), version, &phrases).unwrap();
    let both = render_pack(PackKind::Both, &items, &tokyo(), version, &phrases).unwrap();

    let me_body = "\n## About me\n\nLikes short answers.\n";
    let work_body = "\n## About my work\n\nMakes paper boats.\n";
    let both_body =
        "\n## About me\n\nLikes short answers.\n\n## About my work\n\nMakes paper boats.\n";
    assert_eq!(me, expect_pack("About me", me_body));
    assert_eq!(work, expect_pack("About my work", work_body));
    assert_eq!(both, expect_pack("For every AI", both_body));
    assert!(!me.contains("Makes paper boats."));
    assert!(!work.contains("Likes short answers."));
    assert_eq!(both.matches("Likes short answers.").count(), 1);
    assert_eq!(both.matches("Makes paper boats.").count(), 1);
    assert!(both.find("## About me").unwrap() < both.find("## About my work").unwrap());

    for pack in [&me, &work, &both] {
        assert_pack_rules(pack);
        assert!(pack.contains(&format!("UMI version: {version}\n")));
        assert!(pack.contains("Date: 2026-11-15 09:00 (local time, Asia/Tokyo)\n"));
    }

    let empty = render_pack(PackKind::Me, &[], &tokyo(), version, &phrases).unwrap();
    assert_eq!(
        empty,
        expect_pack(
            "About me",
            "\n## About me\n\nThere is nothing in this pack yet.\n"
        )
    );
    let empty_work = render_pack(PackKind::Work, &[], &tokyo(), version, &phrases).unwrap();
    assert_eq!(
        empty_work,
        expect_pack(
            "About my work",
            "\n## About my work\n\nThere is nothing in this pack yet.\n"
        )
    );
    let empty_both = render_pack(PackKind::Both, &[], &tokyo(), version, &phrases).unwrap();
    assert_eq!(
        empty_both,
        expect_pack(
            "For every AI",
            "\n## About me\n\nThere is nothing in this pack yet.\n\n## About my work\n\nThere is nothing in this pack yet.\n"
        )
    );
    let half = render_pack(
        PackKind::Both,
        &[Item {
            id: 1,
            tag: Tag::Work,
            body: "Makes paper boats.".into(),
            updated_unix_ms: 2,
        }],
        &tokyo(),
        version,
        &phrases,
    )
    .unwrap();
    assert_eq!(
        half,
        expect_pack(
            "For every AI",
            "\n## About me\n\n## About my work\n\nMakes paper boats.\n"
        )
    );
    assert!(!half.contains("There is nothing in this pack yet."));

    let ordered = render_pack(
        PackKind::Me,
        &[
            Item {
                id: 2,
                tag: Tag::Me,
                body: "second".into(),
                updated_unix_ms: 5,
            },
            Item {
                id: 1,
                tag: Tag::Me,
                body: "first".into(),
                updated_unix_ms: 5,
            },
            Item {
                id: 3,
                tag: Tag::Me,
                body: "older".into(),
                updated_unix_ms: 1,
            },
        ],
        &tokyo(),
        version,
        &phrases,
    )
    .unwrap();
    let older_at = ordered.find("older").unwrap();
    let first_at = ordered.find("first").unwrap();
    let second_at = ordered.find("second").unwrap();
    assert!(older_at < first_at && first_at < second_at);

    let lines = render_pack(
        PackKind::Me,
        &[Item {
            id: 1,
            tag: Tag::Me,
            body: "a\r\nb\rc".into(),
            updated_unix_ms: 1,
        }],
        &tokyo(),
        version,
        &phrases,
    )
    .unwrap();
    assert!(!lines.contains('\r'));
    assert!(lines.contains("a\nb\nc\n"));

    let handed = render_pack(PackKind::Me, &items, &tokyo(), "0.0.0-fixture", &phrases).unwrap();
    assert!(handed.contains("UMI version: 0.0.0-fixture\n"));
    assert!(!handed.contains(&format!("UMI version: {version}\n")));
}

#[test]
fn pack_body_has_only_the_notes() {
    let phrases = load_phrases();
    let temp = TempDb::new();
    let mut store = Store::open(&temp.db()).unwrap();
    store.add(Tag::Me, "Likes short answers.", 1).unwrap();
    store.add(Tag::Work, "Makes paper boats.", 2).unwrap();
    let items = store.list().unwrap();

    let me = render_pack_body(PackKind::Me, &items, &phrases);
    let work = render_pack_body(PackKind::Work, &items, &phrases);
    let both = render_pack_body(PackKind::Both, &items, &phrases);

    assert_eq!(me, "## About me\n\nLikes short answers.\n");
    assert_eq!(work, "## About my work\n\nMakes paper boats.\n");
    assert_eq!(
        both,
        "## About me\n\nLikes short answers.\n\n## About my work\n\nMakes paper boats.\n"
    );
    let empty = render_pack_body(PackKind::Me, &[], &phrases);
    assert_eq!(empty, "## About me\n\nThere is nothing in this pack yet.\n");

    for body in [&me, &work, &both] {
        assert!(!body.contains(WARNING_EN));
        assert!(!body.contains(WARNING_JA));
        assert!(!body.contains("Pack:"));
        assert!(!body.contains("UMI version:"));
        assert!(!body.contains("Size:"));
        assert!(!body.contains('\r'));
        assert!(body.starts_with("## "));
        assert!(body.ends_with('\n'));
    }
}

#[test]
fn pack_size_counts_utf8_bytes_below_the_header() {
    let phrases = load_phrases();
    let pack = render_pack(
        PackKind::Me,
        &[Item {
            id: 1,
            tag: Tag::Me,
            body: "紙".into(),
            updated_unix_ms: 1,
        }],
        &tokyo(),
        env!("CARGO_PKG_VERSION"),
        &phrases,
    )
    .unwrap();
    let body = body_after_size(&pack);
    assert_ne!(body.len(), body.chars().count());
    assert!(body.contains("紙"));
    assert_pack_rules(&pack);
}

#[test]
fn pack_warning_comes_from_the_catalog() {
    let mut en = sample_catalog("say \"hi\"");
    let ja = sample_catalog("取り消し");
    let phrases = Phrases::from_catalogs(&en, &ja).unwrap();
    let pack = render_pack(
        PackKind::Me,
        &[],
        &tokyo(),
        env!("CARGO_PKG_VERSION"),
        &phrases,
    )
    .unwrap();
    assert!(pack.starts_with("say \"hi\"\n取り消し\n"));
    assert!(pack.find("say \"hi\"").unwrap() < pack.find("取り消し").unwrap());

    en = en.replacen("warning", "missing", 1);
    let err = Phrases::from_catalogs(&en, &ja).unwrap_err();
    assert_eq!(err.kind, ErrorKind::MissingPhrase);

    let ja_missing = sample_catalog("取り消し").replacen("warning", "missing", 1);
    let err = Phrases::from_catalogs(&sample_catalog("keep"), &ja_missing).unwrap_err();
    assert_eq!(err.kind, ErrorKind::MissingPhrase);

    let broken = sample_catalog("line\nbreak");
    let phrases = Phrases::from_catalogs(&broken, &sample_catalog("取り消し"));
    assert_eq!(phrases.unwrap_err().kind, ErrorKind::BadPhrase);

    let dup = "{\"warning\":{\"text\":\"a\"},\"warning\":{\"text\":\"b\"}}";
    assert_eq!(
        Phrases::from_catalogs(dup, &sample_catalog("取り消し"))
            .unwrap_err()
            .kind,
        ErrorKind::Json
    );

    assert_eq!(
        render_pack(
            PackKind::Me,
            &[],
            &LocalStamp {
                month: 0,
                ..tokyo()
            },
            env!("CARGO_PKG_VERSION"),
            &load_phrases(),
        )
        .unwrap_err()
        .kind,
        ErrorKind::BadStamp
    );
    assert_eq!(
        render_pack(PackKind::Me, &[], &tokyo(), "", &load_phrases())
            .unwrap_err()
            .kind,
        ErrorKind::BadVersion
    );
}

#[test]
fn local_stamp_names_the_zone() {
    let stamp = local_stamp_now();
    assert!((2026..=2100).contains(&stamp.year));
    assert!((1..=12).contains(&stamp.month));
    assert!((1..=31).contains(&stamp.day));
    assert!(stamp.hour <= 23);
    assert!(stamp.minute <= 59);
    assert!(!stamp.timezone_name.is_empty());
    assert!(!stamp.timezone_name.contains('\n'));
    assert!(!stamp.timezone_name.contains('\r'));

    let pack = render_pack(
        PackKind::Me,
        &[],
        &stamp,
        env!("CARGO_PKG_VERSION"),
        &load_phrases(),
    )
    .unwrap();
    let needle = format!("(local time, {})", stamp.timezone_name);
    assert!(pack.contains(&needle), "{pack}");
    assert_pack_rules(&pack);
}

#[test]
fn source_has_no_home_path_and_no_quiet_ai_write() {
    let root = repo_root();
    let mut rust_files = Vec::new();
    walk_rust(&root.join("src"), &mut rust_files);
    assert!(!rust_files.is_empty());
    for path in rust_files {
        let text = fs::read_to_string(&path).unwrap();
        for banned in [
            "LOCALAPPDATA",
            "USERPROFILE",
            "home_dir",
            "\"HOME\"",
            "openai",
            "anthropic",
            "ai_write",
            "thread::spawn",
            "insert into",
            "delete from",
            WARNING_EN,
            WARNING_JA,
        ] {
            assert!(
                !text.contains(banned),
                "{} contains {banned}",
                path.display()
            );
        }
    }

    let sql_dir = root.join("src/store/sql");
    let mut sql = String::new();
    for entry in fs::read_dir(&sql_dir).unwrap() {
        let path = entry.unwrap().path();
        sql.push_str(&fs::read_to_string(&path).unwrap());
        sql.push('\n');
    }
    assert_eq!(sql.matches("insert into").count(), 7);
    assert_eq!(sql.matches("delete from").count(), 3);
    assert_eq!(sql.matches("update items").count(), 1);
    assert_eq!(sql.matches("insert into items").count(), 2);
    assert_eq!(sql.matches("insert into suggestions").count(), 1);
    assert_eq!(sql.matches("delete from items").count(), 2);
    assert_eq!(sql.matches("delete from suggestions").count(), 1);
}

fn expect_pack(pack_name: &str, body: &str) -> String {
    let version = env!("CARGO_PKG_VERSION");
    let mut out = String::new();
    out.push_str(WARNING_EN);
    out.push('\n');
    out.push_str(WARNING_JA);
    out.push_str("\n\nPack: ");
    out.push_str(pack_name);
    out.push_str("\nDate: 2026-11-15 09:00 (local time, Asia/Tokyo)\nUMI version: ");
    out.push_str(version);
    out.push_str("\nSize: ");
    out.push_str(&body.len().to_string());
    out.push_str(" bytes of the text below this header\n");
    out.push_str(body);
    out
}

fn assert_pack_rules(pack: &str) {
    assert!(pack.starts_with(WARNING_EN));
    let en_at = pack.find(WARNING_EN).unwrap();
    let ja_at = pack.find(WARNING_JA).unwrap();
    let pack_at = pack.find("\nPack:").unwrap();
    let date_at = pack.find("\nDate:").unwrap();
    let version_at = pack.find("\nUMI version:").unwrap();
    let size_at = pack.find("\nSize:").unwrap();
    assert!(en_at < ja_at && ja_at < pack_at);
    assert!(pack_at < date_at && date_at < version_at && version_at < size_at);
    let body = body_after_size(pack);
    let line = pack
        .lines()
        .find(|line| line.starts_with("Size: "))
        .unwrap();
    let number: usize = line.split_whitespace().nth(1).unwrap().parse().unwrap();
    assert_eq!(body.len(), number);
    assert!(!pack.contains('\r'));
    assert!(pack.ends_with('\n'));
    assert!(!pack.ends_with("\n\n"));
}

fn body_after_size(pack: &str) -> &str {
    let mut offset = 0;
    for line in pack.split_inclusive('\n') {
        if line.starts_with("Size: ") {
            return &pack[offset + line.len()..];
        }
        offset += line.len();
    }
    panic!("missing size line");
}

fn tokyo() -> LocalStamp {
    LocalStamp {
        year: 2026,
        month: 11,
        day: 15,
        hour: 9,
        minute: 0,
        timezone_name: "Asia/Tokyo".into(),
    }
}

fn load_phrases() -> Phrases {
    let root = repo_root();
    Phrases::from_files(&root.join("i18n/en.json"), &root.join("i18n/ja.json")).unwrap()
}

fn sample_catalog(warning: &str) -> String {
    let keys = [
        "empty_pack",
        "header_date",
        "header_pack",
        "header_size",
        "header_version",
        "local_time",
        "pack_name_both",
        "pack_name_me",
        "pack_name_work",
        "section_me",
        "section_work",
        "size_note",
        "warning",
    ];
    let mut out = String::from("{");
    for (index, key) in keys.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let text = if *key == "warning" { warning } else { *key };
        out.push('"');
        out.push_str(key);
        out.push_str("\":{\"text\":");
        push_json_string(&mut out, text);
        out.push('}');
    }
    out.push('}');
    out
}

fn push_json_string(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out.push('"');
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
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

struct TempDb {
    dir: PathBuf,
}

impl TempDb {
    fn new() -> Self {
        let temp = std::env::temp_dir().canonicalize().expect("temp directory");
        assert_temp_only(&temp);
        let dir = temp.join(unique_name());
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

fn assert_temp_only(path: &Path) {
    // Windows canonicalize adds a \\?\ prefix; temp_dir() often does not.
    // Compare stripped forms so store/pack tests can prove on Windows.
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
    let rendered = path.to_string_lossy();
    assert!(!rendered.to_ascii_uppercase().contains(r"LOCALAPPDATA\UMI"));
    assert!(!rendered.contains("USERPROFILE"));
}

fn strip_verbatim(path: &Path) -> PathBuf {
    let rendered = path.to_string_lossy();
    if let Some(rest) = rendered.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

fn unique_name() -> String {
    static TICKET: AtomicU64 = AtomicU64::new(1);
    let ticket = TICKET.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    format!("umi-m1-{}-{}-{}", std::process::id(), nanos, ticket)
}
