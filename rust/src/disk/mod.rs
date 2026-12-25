//! btrfs on-disk format definitions.
//!
//! Plain `#[repr(C)]` structs with little-endian integer fields, mirroring
//! `kernel-shared/uapi/btrfs_tree.h`, in the same order. Struct and field names
//! are the C names without the `btrfs_` prefix, in Rust casing. Every struct
//! has a compile-time size check. There is no I/O; read the structs with
//! `zerocopy`, e.g. `SuperBlock::ref_from_bytes(buf)`.
//!
//! [`csum`] computes the checksums and [`block`] splits a tree block into its
//! header and items.
//!
//! Flexible array members (`btrfs_leaf`, `btrfs_node`, `btrfs_stripe_extent`)
//! have no struct: a leaf is a [`Header`] followed by [`Item`]s, a node a header
//! followed by [`KeyPtr`]s, and a stripe extent is a sequence of
//! [`RaidStride`]. Trailing names and extra stripes (`btrfs_inode_ref`,
//! `btrfs_dir_item`, `btrfs_chunk`, ...) follow the fixed part in the item
//! payload.

pub mod block;
pub mod btrfs_tree;
pub mod consts;
pub mod csum;

pub use btrfs_tree::*;
pub use zerocopy::little_endian::{U16 as Le16, U32 as Le32, U64 as Le64};
