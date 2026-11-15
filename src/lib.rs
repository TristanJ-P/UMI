//! UMI app library.
//!
//! The memory store and the three pack generators live here.
//! The window does not.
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
mod store;

pub use error::{Error, ErrorKind};
pub use pack::{local_stamp_now, render_pack, LocalStamp, PackKind, Phrases};
pub use store::{Item, Store, Tag};
