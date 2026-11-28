//! The backup button's rules: both files, or nothing.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use umi::backup_memory;
use umi::Session;

fn catalogs() -> (String, String) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    (
        fs::read_to_string(root.join("i18n/en.json")).unwrap(),
        fs::read_to_string(root.join("i18n/ja.json")).unwrap(),
    )
}

struct Temp {
    dir: PathBuf,
}

impl Temp {
    fn new(name: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("umi-backup-{name}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        Self { dir }
    }

    fn path(&self) -> PathBuf {
        self.dir.join("memory.sqlite")
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn open(path: &Path) -> Session {
    let (en, ja) = catalogs();
    Session::open(path, &en, &ja, env!("CARGO_PKG_VERSION")).unwrap()
}

fn digest(path: &Path) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(fs::read(path).unwrap());
    let out = hasher.finalize();
    let mut bytes = [0u8; 32];
    bytes.copy_from_slice(&out);
    bytes
}

#[test]
fn backup_copies_memory_and_reopens() {
    let temp = Temp::new("pair");
    let db = temp.path();
    {
        let mut session = open(&db);
        session.add("me", "Likes short answers.").unwrap();
        session.add("work", "Makes paper boats.").unwrap();
    }

    #[cfg(not(windows))]
    {
        let key = umi::key_path(&db);
        assert!(key.is_file(), "the Linux key file should exist");
    }
    #[cfg(windows)]
    assert!(
        !umi::key_path(&db).exists(),
        "Windows stores its key with DPAPI"
    );

    let memory_before = digest(&db);
    #[cfg(not(windows))]
    let key_before = digest(&umi::key_path(&db));

    let root = temp.dir.join("UMI backups");
    let backup = backup_memory(&db, &root).unwrap();

    assert!(backup.folder.starts_with(&root));
    let folder_name = backup.folder.file_name().unwrap().to_string_lossy();
    let mut parts = folder_name.split(' ');
    let date = parts.next().unwrap_or("");
    let time = parts.next().unwrap_or("");
    assert_eq!(date.len(), 10, "date in the folder name: {folder_name}");
    assert_eq!(time.len(), 5, "time in the folder name: {folder_name}");

    assert!(backup.memory.is_file());
    assert_eq!(
        backup.memory.file_name().unwrap(),
        std::ffi::OsStr::new("memory.sqlite")
    );

    #[cfg(not(windows))]
    {
        let key_copy = backup
            .key
            .clone()
            .expect("Linux backup includes the key file");
        assert!(key_copy.is_file());
        assert_eq!(
            key_copy.file_name().unwrap(),
            std::ffi::OsStr::new("memory.sqlite.key")
        );

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&key_copy).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        assert_eq!(
            digest(&umi::key_path(&db)),
            key_before,
            "the original key is untouched"
        );
    }
    #[cfg(windows)]
    assert!(
        backup.key.is_none(),
        "Windows backup needs no separate key file"
    );

    assert_eq!(
        digest(&db),
        memory_before,
        "the original memory is untouched"
    );

    // The copied memory file (and key file on Linux) opens on its own and keeps the items.
    let reopened = open(&backup.memory);
    let items = reopened.snapshot_json().unwrap();
    assert!(items.contains("Likes short answers."));
    assert!(items.contains("Makes paper boats."));
    assert!(reopened
        .pack("me")
        .unwrap()
        .contains("Likes short answers."));
    assert!(reopened
        .pack("work")
        .unwrap()
        .contains("Makes paper boats."));
    assert!(reopened.pack("both").unwrap().contains("paper boats"));
}

#[cfg(not(windows))]
#[test]
fn a_missing_key_refuses_and_writes_nothing() {
    let temp = Temp::new("nokey");
    let db = temp.path();
    {
        let mut session = open(&db);
        session.add("me", "Likes short answers.").unwrap();
    }
    fs::remove_file(umi::key_path(&db)).unwrap();

    let root = temp.dir.join("UMI backups");
    let err = backup_memory(&db, &root).unwrap_err();
    assert_eq!(err.detail(), "backup_no_key");
    assert!(
        !root.exists() || fs::read_dir(&root).unwrap().next().is_none(),
        "no backup folder should be left behind"
    );
}

#[cfg(unix)]
#[test]
fn an_unreadable_key_refuses_and_writes_nothing() {
    use std::os::unix::fs::PermissionsExt;

    let temp = Temp::new("badkey");
    let db = temp.path();
    {
        let mut session = open(&db);
        session.add("me", "Likes short answers.").unwrap();
    }
    let key = umi::key_path(&db);
    let mut permissions = fs::metadata(&key).unwrap().permissions();
    permissions.set_mode(0o000);
    fs::set_permissions(&key, permissions).unwrap();
    if fs::File::open(&key).is_ok() {
        eprintln!("skipping: this user can read a file whose mode is 000 (running as root)");
        return;
    }

    let root = temp.dir.join("UMI backups");
    let err = backup_memory(&db, &root).unwrap_err();
    assert_eq!(err.detail(), "backup_no_key");
    assert!(!root.exists() || fs::read_dir(&root).unwrap().next().is_none());
}
