//! Reading a btrfs filesystem, on top of [`crate::disk`].

pub mod error;
pub mod superblock;

pub use error::{Error, Result};
