//! UMI app library.
//!
//! The memory store and the three pack generators live here.
//! The desktop window calls this library. It does not keep a second copy of that logic.
//! A headless read uses the same store and the same grant rules.
//! Sockets are allowed only in the `network` module.
//!
//! The working store is SQLite in memory. SQLite is a small database.
//! The file on disk is sealed. The raw key is not stored next to that file.
//! Windows wraps the key for the signed-in user. Other systems use the
//! operating-system user key. The program does not ask for a password.

#![forbid(unsafe_code)]

pub mod backup;
pub mod network;

mod catalog;
mod clock;
mod error;
mod pack;
mod session;
mod smoke;
mod store;
mod token;

pub use backup::{backup_memory, key_path, Backup};
pub use error::{Error, ErrorKind};
pub use pack::{local_stamp_now, render_pack, render_pack_body, LocalStamp, PackKind, Phrases};
pub use session::{absolute_memory_path, catalog_text, memory_file, Session};
pub use smoke::{run_smoke, SmokeStep, SMOKE_NOTE};
pub use store::{Grant, Item, ReadLogEntry, Store, Suggestion, Tag};
