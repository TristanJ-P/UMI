//! Live Windows poke of DPAPI seal → reopen with no password.
//!
//! Creates a temp memory file through the store, proves the on-disk bytes
//! start with `UMIENC1` and wrap id 1 (DPAPI), proves a raw DPAPI
//! protect/unprotect round-trip, then reopens the file with no typed
//! password and reads the fixture sentence back. Local helper only. CI does
//! not run it. Linux CI still does not prove DPAPI.

#[cfg(not(windows))]
fn main() {
    eprintln!("dpapi_windows_poke is for Windows only");
    std::process::exit(1);
}

#[cfg(windows)]
fn main() {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};
    use umi::{Store, Tag};

    assert_eq!(
        umi_seal::wrap_kind(),
        1,
        "this Windows build must report wrap_kind 1 (DPAPI)"
    );

    let mut dek = [0u8; 32];
    getrandom::getrandom(&mut dek).expect("random dek");
    // DPAPI ignores the path; the Linux key file is what uses it.
    let wrapped =
        umi_seal::protect_key(&dek, std::path::Path::new("dpapi-poke")).expect("CryptProtectData");
    assert_ne!(
        wrapped.as_slice(),
        dek.as_slice(),
        "DPAPI must change the bytes"
    );
    let opened = umi_seal::unprotect_key(&wrapped, std::path::Path::new("dpapi-poke"))
        .expect("CryptUnprotectData");
    assert_eq!(
        opened.as_slice(),
        dek.as_slice(),
        "same signed-in user unwraps"
    );

    let temp = std::env::temp_dir().join(format!(
        "umi-dpapi-poke-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&temp).unwrap();
    let db = temp.join("memory.sqlite");

    let mut store = Store::open(&db).expect("seal via DPAPI");
    store
        .add(Tag::Me, "ZZDPAPISECRETZZ", 1)
        .expect("add fixture");
    drop(store);

    let bytes = fs::read(&db).expect("read sealed file");
    assert_eq!(&bytes[..8], b"UMIENC1\0", "sealed marker");
    assert!(!bytes.starts_with(b"SQLite format 3\0"));
    assert_eq!(bytes[8], 1, "file version");
    assert_eq!(bytes[9], 1, "wrap id must be DPAPI (1)");
    assert!(
        !bytes
            .windows(b"ZZDPAPISECRETZZ".len())
            .any(|window| window == b"ZZDPAPISECRETZZ"),
        "fixture must not appear in plaintext on disk"
    );
    assert!(
        !bytes.windows(dek.len()).any(|window| window == dek),
        "raw dek must not appear on disk"
    );

    let store = Store::open(&db).expect("reopen with no password");
    let listed = store.list().expect("list");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].body, "ZZDPAPISECRETZZ");
    drop(store);

    let _ = fs::remove_dir_all(&temp);
    println!("PASS windows DPAPI seal->UMIENC1 wrap1->reopen no password");
    println!("wrap_kind={}", umi_seal::wrap_kind());
}
