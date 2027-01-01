//! Experimental Rust implementation of btrfs-progs.
//!
//! [`disk`] has the on-disk format, and [`fs`] reads a filesystem. The commands
//! are in the binary.

pub mod disk;
pub mod fs;
pub mod sizes;
