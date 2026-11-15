//! UMI app library.
//!
//! The memory store and the three pack generators live here.
//! The desktop window calls this library. It does not keep a second copy of that logic.
//! A headless read uses the same store and the same grant rules.
//! Sockets are allowed only in the `network` module.
//!
//! The store is one ordinary SQLite file. SQLite is a small database kept in
//! one file on the computer. The file is not encrypted.

#![forbid(unsafe_code)]

pub mod network;

mod catalog;
mod clock;
mod error;
mod pack;
mod session;
mod store;
mod token;

pub use error::{Error, ErrorKind};
pub use pack::{local_stamp_now, render_pack, LocalStamp, PackKind, Phrases};
pub use session::{absolute_memory_path, catalog_text, memory_file, Session};
pub use store::{Grant, Item, ReadLogEntry, Store, Tag};
