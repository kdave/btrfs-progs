//! Constants from `kernel-shared/uapi/btrfs_tree.h` and `btrfs.h`.
//!
//! One module per group, named after the C prefix without `BTRFS_` and the
//! group suffix, e.g. `BTRFS_ROOT_TREE_OBJECTID` is `objectid::ROOT_TREE`.
//! Key types are associated consts of [`crate::disk::KeyType`]. Each constant is
//! documented with the C macro it mirrors.

use crate::sizes::*;

pub mod limits {
    use crate::sizes::*;
    /// `BTRFS_MAX_LEVEL`
    pub const MAX_LEVEL: usize = 8;
    /// `BTRFS_NAME_LEN`
    pub const NAME_LEN: usize = 255;
    /// `BTRFS_LINK_MAX`
    pub const LINK_MAX: usize = SZ_64K;
    /// `BTRFS_CSUM_SIZE`
    pub const CSUM_SIZE: usize = 32;
    /// `BTRFS_FSID_SIZE`
    pub const FSID_SIZE: usize = 16;
    /// `BTRFS_UUID_SIZE`
    pub const UUID_SIZE: usize = 16;
    /// `BTRFS_LABEL_SIZE`
    pub const LABEL_SIZE: usize = 256;
    /// `BTRFS_SYSTEM_CHUNK_ARRAY_SIZE`
    pub const SYSTEM_CHUNK_ARRAY_SIZE: usize = SZ_2K;
    /// `BTRFS_NUM_BACKUP_ROOTS`
    pub const NUM_BACKUP_ROOTS: usize = 4;
    /// `BTRFS_DEV_STAT_VALUES_MAX`
    pub const DEV_STAT_VALUES_MAX: usize = 5;
    /// `BTRFS_MAX_METADATA_BLOCKSIZE`
    /// No NODESIZE_MIN, as it will be sectorsize.
    pub const NODESIZE_MAX: usize = SZ_64K;
    /// Proper limits on sectorsize.
    pub const SECTORSIZE_MIN: usize = SZ_4K;
    pub const SECTORSIZE_MAX: usize = SZ_64K;
}

pub mod magic {
    /// `BTRFS_MAGIC`
    pub const BTRFS: u64 = 0x4D5F_5366_5248_425F;
}

pub mod objectid {
    /// `BTRFS_ROOT_TREE_OBJECTID`
    pub const ROOT_TREE: u64 = 1;
    /// `BTRFS_EXTENT_TREE_OBJECTID`
    pub const EXTENT_TREE: u64 = 2;
    /// `BTRFS_CHUNK_TREE_OBJECTID`
    pub const CHUNK_TREE: u64 = 3;
    /// `BTRFS_DEV_TREE_OBJECTID`
    pub const DEV_TREE: u64 = 4;
    /// `BTRFS_FS_TREE_OBJECTID`
    pub const FS_TREE: u64 = 5;
    /// `BTRFS_ROOT_TREE_DIR_OBJECTID`
    pub const ROOT_TREE_DIR: u64 = 6;
    /// `BTRFS_CSUM_TREE_OBJECTID`
    pub const CSUM_TREE: u64 = 7;
    /// `BTRFS_QUOTA_TREE_OBJECTID`
    pub const QUOTA_TREE: u64 = 8;
    /// `BTRFS_UUID_TREE_OBJECTID`
    pub const UUID_TREE: u64 = 9;
    /// `BTRFS_FREE_SPACE_TREE_OBJECTID`
    pub const FREE_SPACE_TREE: u64 = 10;
    /// `BTRFS_BLOCK_GROUP_TREE_OBJECTID`
    pub const BLOCK_GROUP_TREE: u64 = 11;
    /// `BTRFS_RAID_STRIPE_TREE_OBJECTID`
    pub const RAID_STRIPE_TREE: u64 = 12;
    /// `BTRFS_REMAP_TREE_OBJECTID`
    pub const REMAP_TREE: u64 = 13;
    /// `BTRFS_DEV_STATS_OBJECTID`
    pub const DEV_STATS: u64 = 0;
    /// `BTRFS_BALANCE_OBJECTID`
    pub const BALANCE: u64 = (-4i64) as u64;
    /// `BTRFS_ORPHAN_OBJECTID`
    pub const ORPHAN: u64 = (-5i64) as u64;
    /// `BTRFS_TREE_LOG_OBJECTID`
    pub const TREE_LOG: u64 = (-6i64) as u64;
    /// `BTRFS_TREE_LOG_FIXUP_OBJECTID`
    pub const TREE_LOG_FIXUP: u64 = (-7i64) as u64;
    /// `BTRFS_TREE_RELOC_OBJECTID`
    pub const TREE_RELOC: u64 = (-8i64) as u64;
    /// `BTRFS_DATA_RELOC_TREE_OBJECTID`
    pub const DATA_RELOC_TREE: u64 = (-9i64) as u64;
    /// `BTRFS_EXTENT_CSUM_OBJECTID`
    pub const EXTENT_CSUM: u64 = (-10i64) as u64;
    /// `BTRFS_FREE_SPACE_OBJECTID`
    pub const FREE_SPACE: u64 = (-11i64) as u64;
    /// `BTRFS_FREE_INO_OBJECTID`
    pub const FREE_INO: u64 = (-12i64) as u64;
    /// `BTRFS_CSUM_CHANGE_OBJECTID`
    pub const CSUM_CHANGE: u64 = (-13i64) as u64;
    /// `BTRFS_MULTIPLE_OBJECTIDS`
    pub const MULTIPLE: u64 = (-255i64) as u64;
    /// `BTRFS_FIRST_FREE_OBJECTID`
    pub const FIRST_FREE: u64 = 256;
    /// `BTRFS_LAST_FREE_OBJECTID`
    pub const LAST_FREE: u64 = (-256i64) as u64;
    /// `BTRFS_FIRST_CHUNK_TREE_OBJECTID`
    pub const FIRST_CHUNK_TREE: u64 = 256;
    /// `BTRFS_DEV_ITEMS_OBJECTID`
    pub const DEV_ITEMS: u64 = 1;
    /// `BTRFS_BTREE_INODE_OBJECTID`
    pub const BTREE_INODE: u64 = 1;
    /// `BTRFS_EMPTY_SUBVOL_DIR_OBJECTID`
    pub const EMPTY_SUBVOL_DIR: u64 = 2;
    /// `BTRFS_DEV_REPLACE_DEVID`
    pub const DEV_REPLACE_DEVID: u64 = 0;
}

pub mod csum_type {
    /// `BTRFS_CSUM_TYPE_CRC32`
    pub const CRC32: u16 = 0;
    /// `BTRFS_CSUM_TYPE_XXHASH`
    pub const XXHASH: u16 = 1;
    /// `BTRFS_CSUM_TYPE_SHA256`
    pub const SHA256: u16 = 2;
    /// `BTRFS_CSUM_TYPE_BLAKE2`
    pub const BLAKE2: u16 = 3;
}

/// `btrfs_dir_item.type`
pub mod file_type {
    /// `BTRFS_FT_UNKNOWN`
    pub const UNKNOWN: u8 = 0;
    /// `BTRFS_FT_REG_FILE`
    pub const REG_FILE: u8 = 1;
    /// `BTRFS_FT_DIR`
    pub const DIR: u8 = 2;
    /// `BTRFS_FT_CHRDEV`
    pub const CHRDEV: u8 = 3;
    /// `BTRFS_FT_BLKDEV`
    pub const BLKDEV: u8 = 4;
    /// `BTRFS_FT_FIFO`
    pub const FIFO: u8 = 5;
    /// `BTRFS_FT_SOCK`
    pub const SOCK: u8 = 6;
    /// `BTRFS_FT_SYMLINK`
    pub const SYMLINK: u8 = 7;
    /// `BTRFS_FT_XATTR`
    pub const XATTR: u8 = 8;
    /// `BTRFS_FT_MAX`
    pub const MAX: u8 = 9;
    /// `BTRFS_FT_ENCRYPTED`
    pub const ENCRYPTED: u8 = 0x80;
}

/// `btrfs_inode_item.flags`
pub mod inode_flag {
    /// `BTRFS_INODE_NODATASUM`
    pub const NODATASUM: u64 = 1 << 0;
    /// `BTRFS_INODE_NODATACOW`
    pub const NODATACOW: u64 = 1 << 1;
    /// `BTRFS_INODE_READONLY`
    pub const READONLY: u64 = 1 << 2;
    /// `BTRFS_INODE_NOCOMPRESS`
    pub const NOCOMPRESS: u64 = 1 << 3;
    /// `BTRFS_INODE_PREALLOC`
    pub const PREALLOC: u64 = 1 << 4;
    /// `BTRFS_INODE_SYNC`
    pub const SYNC: u64 = 1 << 5;
    /// `BTRFS_INODE_IMMUTABLE`
    pub const IMMUTABLE: u64 = 1 << 6;
    /// `BTRFS_INODE_APPEND`
    pub const APPEND: u64 = 1 << 7;
    /// `BTRFS_INODE_NODUMP`
    pub const NODUMP: u64 = 1 << 8;
    /// `BTRFS_INODE_NOATIME`
    pub const NOATIME: u64 = 1 << 9;
    /// `BTRFS_INODE_DIRSYNC`
    pub const DIRSYNC: u64 = 1 << 10;
    /// `BTRFS_INODE_COMPRESS`
    pub const COMPRESS: u64 = 1 << 11;
    /// `BTRFS_INODE_ENCRYPT`
    pub const ENCRYPT: u64 = 1 << 12;
    /// `BTRFS_INODE_ROOT_ITEM_INIT`
    pub const ROOT_ITEM_INIT: u64 = 1 << 31;
    /// `BTRFS_INODE_FLAG_MASK`
    pub const MASK: u64 = NODATASUM
        | NODATACOW
        | READONLY
        | NOCOMPRESS
        | PREALLOC
        | SYNC
        | IMMUTABLE
        | APPEND
        | NODUMP
        | NOATIME
        | DIRSYNC
        | COMPRESS
        | ENCRYPT
        | ROOT_ITEM_INIT;
}

pub mod inode_ro_flag {
    /// `BTRFS_INODE_RO_VERITY`
    pub const VERITY: u64 = 1 << 0;
    /// `BTRFS_INODE_RO_FLAG_MASK`
    pub const MASK: u64 = VERITY;
}

/// `btrfs_header.flags`
pub mod header_flag {
    /// `BTRFS_HEADER_FLAG_WRITTEN`
    pub const WRITTEN: u64 = 1 << 0;
    /// `BTRFS_HEADER_FLAG_RELOC`
    pub const RELOC: u64 = 1 << 1;
}

/// `btrfs_super_block.flags`
pub mod super_flag {
    /// `BTRFS_SUPER_FLAG_ERROR`
    pub const ERROR: u64 = 1 << 2;
    /// `BTRFS_SUPER_FLAG_SEEDING`
    pub const SEEDING: u64 = 1 << 32;
    /// `BTRFS_SUPER_FLAG_METADUMP`
    pub const METADUMP: u64 = 1 << 33;
    /// `BTRFS_SUPER_FLAG_METADUMP_V2`
    pub const METADUMP_V2: u64 = 1 << 34;
    /// `BTRFS_SUPER_FLAG_CHANGING_FSID`
    pub const CHANGING_FSID: u64 = 1 << 35;
    /// `BTRFS_SUPER_FLAG_CHANGING_FSID_V2`
    pub const CHANGING_FSID_V2: u64 = 1 << 36;
    /// `BTRFS_SUPER_FLAG_CHANGING_BG_TREE`
    pub const CHANGING_BG_TREE: u64 = 1 << 38;
    /// `BTRFS_SUPER_FLAG_CHANGING_DATA_CSUM`
    pub const CHANGING_DATA_CSUM: u64 = 1 << 39;
    /// `BTRFS_SUPER_FLAG_CHANGING_META_CSUM`
    pub const CHANGING_META_CSUM: u64 = 1 << 40;
}

/// `btrfs_extent_item.flags`
pub mod extent_flag {
    /// `BTRFS_EXTENT_FLAG_DATA`
    pub const DATA: u64 = 1 << 0;
    /// `BTRFS_EXTENT_FLAG_TREE_BLOCK`
    pub const TREE_BLOCK: u64 = 1 << 1;
    /// `BTRFS_BLOCK_FLAG_FULL_BACKREF`
    pub const FULL_BACKREF: u64 = 1 << 8;
    /// `BTRFS_EXTENT_FLAG_SUPER`
    pub const SUPER: u64 = 1 << 48;
}

pub mod backref_rev {
    /// `BTRFS_BACKREF_REV_MAX`
    pub const MAX: u64 = 256;
    /// `BTRFS_BACKREF_REV_SHIFT`
    pub const SHIFT: u64 = 56;
    /// `BTRFS_BACKREF_REV_MASK`
    pub const MASK: u64 = (MAX - 1) << SHIFT;
    /// `BTRFS_OLD_BACKREF_REV`
    pub const OLD: u64 = 0;
    /// `BTRFS_MIXED_BACKREF_REV`
    pub const MIXED: u64 = 1;
}

/// `btrfs_file_extent_item.type`
pub mod file_extent_type {
    /// `BTRFS_FILE_EXTENT_INLINE`
    pub const INLINE: u8 = 0;
    /// `BTRFS_FILE_EXTENT_REG`
    pub const REG: u8 = 1;
    /// `BTRFS_FILE_EXTENT_PREALLOC`
    pub const PREALLOC: u8 = 2;
    /// `BTRFS_NR_FILE_EXTENT_TYPES`
    pub const NR_TYPES: u8 = 3;
}

/// `btrfs_file_extent_item.compression`
pub mod compress_type {
    /// `BTRFS_COMPRESS_NONE`
    pub const NONE: u8 = 0;
    /// `BTRFS_COMPRESS_ZLIB`
    pub const ZLIB: u8 = 1;
    /// `BTRFS_COMPRESS_LZO`
    pub const LZO: u8 = 2;
    /// `BTRFS_COMPRESS_ZSTD`
    pub const ZSTD: u8 = 3;
    /// `BTRFS_COMPRESS_LAST`
    pub const LAST: u8 = 4;
}

/// `btrfs_file_extent_item.encryption`
pub mod encryption {
    /// `BTRFS_ENCRYPTION_NONE`
    pub const NONE: u8 = 0;
    /// `BTRFS_ENCRYPTION_FSCRYPT`
    pub const FSCRYPT: u8 = 1;
    /// `BTRFS_NR_ENCRYPTION_TYPES`
    pub const NR_TYPES: u8 = 2;
}

/// `btrfs_free_space_entry.type`
pub mod free_space_entry_type {
    /// `BTRFS_FREE_SPACE_EXTENT`
    pub const EXTENT: u8 = 1;
    /// `BTRFS_FREE_SPACE_BITMAP`
    pub const BITMAP: u8 = 2;
}

/// `btrfs_free_space_info.flags`
pub mod free_space_info_flag {
    /// `BTRFS_FREE_SPACE_USING_BITMAPS`
    pub const USING_BITMAPS: u32 = 1 << 0;
}

/// `btrfs_root_item.flags`
pub mod root_flag {
    /// `BTRFS_ROOT_SUBVOL_RDONLY`
    pub const SUBVOL_RDONLY: u64 = 1 << 0;
    /// `BTRFS_ROOT_SUBVOL_DEAD`
    pub const SUBVOL_DEAD: u64 = 1 << 48;
}

/// `btrfs_chunk.type` and `btrfs_block_group_item.flags`
pub mod block_group {
    /// `BTRFS_BLOCK_GROUP_DATA`
    pub const DATA: u64 = 1 << 0;
    /// `BTRFS_BLOCK_GROUP_SYSTEM`
    pub const SYSTEM: u64 = 1 << 1;
    /// `BTRFS_BLOCK_GROUP_METADATA`
    pub const METADATA: u64 = 1 << 2;
    /// `BTRFS_BLOCK_GROUP_RAID0`
    pub const RAID0: u64 = 1 << 3;
    /// `BTRFS_BLOCK_GROUP_RAID1`
    pub const RAID1: u64 = 1 << 4;
    /// `BTRFS_BLOCK_GROUP_DUP`
    pub const DUP: u64 = 1 << 5;
    /// `BTRFS_BLOCK_GROUP_RAID10`
    pub const RAID10: u64 = 1 << 6;
    /// `BTRFS_BLOCK_GROUP_RAID5`
    pub const RAID5: u64 = 1 << 7;
    /// `BTRFS_BLOCK_GROUP_RAID6`
    pub const RAID6: u64 = 1 << 8;
    /// `BTRFS_BLOCK_GROUP_RAID1C3`
    pub const RAID1C3: u64 = 1 << 9;
    /// `BTRFS_BLOCK_GROUP_RAID1C4`
    pub const RAID1C4: u64 = 1 << 10;
    /// `BTRFS_BLOCK_GROUP_REMAPPED`
    pub const REMAPPED: u64 = 1 << 11;
    /// `BTRFS_BLOCK_GROUP_METADATA_REMAP`
    pub const METADATA_REMAP: u64 = 1 << 12;
    /// `BTRFS_AVAIL_ALLOC_BIT_SINGLE`
    pub const AVAIL_ALLOC_BIT_SINGLE: u64 = 1 << 48;
    /// `BTRFS_SPACE_INFO_GLOBAL_RSV`
    pub const SPACE_INFO_GLOBAL_RSV: u64 = 1 << 49;
    /// `BTRFS_BLOCK_GROUP_RESERVED`
    pub const RESERVED: u64 = AVAIL_ALLOC_BIT_SINGLE | SPACE_INFO_GLOBAL_RSV;
    /// `BTRFS_BLOCK_GROUP_TYPE_MASK`
    pub const TYPE_MASK: u64 = DATA | SYSTEM | METADATA | METADATA_REMAP;
    /// `BTRFS_BLOCK_GROUP_PROFILE_MASK`
    pub const PROFILE_MASK: u64 = RAID0 | RAID1 | RAID1C3 | RAID1C4 | RAID5 | RAID6 | DUP | RAID10;
    /// `BTRFS_BLOCK_GROUP_RAID56_MASK`
    pub const RAID56_MASK: u64 = RAID5 | RAID6;
    /// `BTRFS_BLOCK_GROUP_RAID1_MASK`
    pub const RAID1_MASK: u64 = RAID1 | RAID1C3 | RAID1C4;
    /// `BTRFS_EXTENDED_PROFILE_MASK`
    pub const EXTENDED_PROFILE_MASK: u64 = PROFILE_MASK | AVAIL_ALLOC_BIT_SINGLE;
}

pub mod qgroup {
    /// `BTRFS_QGROUP_LEVEL_SHIFT`
    pub const LEVEL_SHIFT: u64 = 48;
    /// `BTRFS_QGROUP_STATUS_VERSION`
    pub const STATUS_VERSION: u64 = 1;
}

/// `btrfs_qgroup_status_item.flags`
pub mod qgroup_status_flag {
    /// `BTRFS_QGROUP_STATUS_FLAG_ON`
    pub const ON: u64 = 1 << 0;
    /// `BTRFS_QGROUP_STATUS_FLAG_RESCAN`
    pub const RESCAN: u64 = 1 << 1;
    /// `BTRFS_QGROUP_STATUS_FLAG_INCONSISTENT`
    pub const INCONSISTENT: u64 = 1 << 2;
    /// `BTRFS_QGROUP_STATUS_FLAG_SIMPLE_MODE`
    pub const SIMPLE_MODE: u64 = 1 << 3;
    /// `BTRFS_QGROUP_STATUS_FLAGS_MASK`
    pub const MASK: u64 = ON | RESCAN | INCONSISTENT | SIMPLE_MODE;
}

/// `btrfs_super_block.compat_ro_flags`
pub mod compat_ro {
    /// `BTRFS_FEATURE_COMPAT_RO_FREE_SPACE_TREE`
    pub const FREE_SPACE_TREE: u64 = 1 << 0;
    /// `BTRFS_FEATURE_COMPAT_RO_FREE_SPACE_TREE_VALID`
    pub const FREE_SPACE_TREE_VALID: u64 = 1 << 1;
    /// `BTRFS_FEATURE_COMPAT_RO_VERITY`
    pub const VERITY: u64 = 1 << 2;
    /// `BTRFS_FEATURE_COMPAT_RO_BLOCK_GROUP_TREE`
    pub const BLOCK_GROUP_TREE: u64 = 1 << 3;
}

/// `btrfs_super_block.incompat_flags`
pub mod incompat {
    /// `BTRFS_FEATURE_INCOMPAT_MIXED_BACKREF`
    pub const MIXED_BACKREF: u64 = 1 << 0;
    /// `BTRFS_FEATURE_INCOMPAT_DEFAULT_SUBVOL`
    pub const DEFAULT_SUBVOL: u64 = 1 << 1;
    /// `BTRFS_FEATURE_INCOMPAT_MIXED_GROUPS`
    pub const MIXED_GROUPS: u64 = 1 << 2;
    /// `BTRFS_FEATURE_INCOMPAT_COMPRESS_LZO`
    pub const COMPRESS_LZO: u64 = 1 << 3;
    /// `BTRFS_FEATURE_INCOMPAT_COMPRESS_ZSTD`
    pub const COMPRESS_ZSTD: u64 = 1 << 4;
    /// `BTRFS_FEATURE_INCOMPAT_BIG_METADATA`
    pub const BIG_METADATA: u64 = 1 << 5;
    /// `BTRFS_FEATURE_INCOMPAT_EXTENDED_IREF`
    pub const EXTENDED_IREF: u64 = 1 << 6;
    /// `BTRFS_FEATURE_INCOMPAT_RAID56`
    pub const RAID56: u64 = 1 << 7;
    /// `BTRFS_FEATURE_INCOMPAT_SKINNY_METADATA`
    pub const SKINNY_METADATA: u64 = 1 << 8;
    /// `BTRFS_FEATURE_INCOMPAT_NO_HOLES`
    pub const NO_HOLES: u64 = 1 << 9;
    /// `BTRFS_FEATURE_INCOMPAT_METADATA_UUID`
    pub const METADATA_UUID: u64 = 1 << 10;
    /// `BTRFS_FEATURE_INCOMPAT_RAID1C34`
    pub const RAID1C34: u64 = 1 << 11;
    /// `BTRFS_FEATURE_INCOMPAT_ZONED`
    pub const ZONED: u64 = 1 << 12;
    /// `BTRFS_FEATURE_INCOMPAT_EXTENT_TREE_V2`
    pub const EXTENT_TREE_V2: u64 = 1 << 13;
    /// `BTRFS_FEATURE_INCOMPAT_RAID_STRIPE_TREE`
    pub const RAID_STRIPE_TREE: u64 = 1 << 14;
    /// `BTRFS_FEATURE_INCOMPAT_ENCRYPT`
    pub const ENCRYPT: u64 = 1 << 15;
    /// `BTRFS_FEATURE_INCOMPAT_SIMPLE_QUOTA`
    pub const SIMPLE_QUOTA: u64 = 1 << 16;
    /// `BTRFS_FEATURE_INCOMPAT_REMAP_TREE`
    pub const REMAP_TREE: u64 = 1 << 17;
}

/// `btrfs_balance_item.flags`
pub mod balance {
    /// `BTRFS_BALANCE_DATA`
    pub const DATA: u64 = 1 << 0;
    /// `BTRFS_BALANCE_SYSTEM`
    pub const SYSTEM: u64 = 1 << 1;
    /// `BTRFS_BALANCE_METADATA`
    pub const METADATA: u64 = 1 << 2;
    /// `BTRFS_BALANCE_TYPE_MASK`
    pub const TYPE_MASK: u64 = DATA | SYSTEM | METADATA;
    /// `BTRFS_BALANCE_FORCE`
    pub const FORCE: u64 = 1 << 3;
    /// `BTRFS_BALANCE_RESUME`
    pub const RESUME: u64 = 1 << 4;
}

/// `btrfs_disk_balance_args.flags`
pub mod balance_args {
    /// `BTRFS_BALANCE_ARGS_PROFILES`
    pub const PROFILES: u64 = 1 << 0;
    /// `BTRFS_BALANCE_ARGS_USAGE`
    pub const USAGE: u64 = 1 << 1;
    /// `BTRFS_BALANCE_ARGS_DEVID`
    pub const DEVID: u64 = 1 << 2;
    /// `BTRFS_BALANCE_ARGS_DRANGE`
    pub const DRANGE: u64 = 1 << 3;
    /// `BTRFS_BALANCE_ARGS_VRANGE`
    pub const VRANGE: u64 = 1 << 4;
    /// `BTRFS_BALANCE_ARGS_LIMIT`
    pub const LIMIT: u64 = 1 << 5;
    /// `BTRFS_BALANCE_ARGS_LIMIT_RANGE`
    pub const LIMIT_RANGE: u64 = 1 << 6;
    /// `BTRFS_BALANCE_ARGS_STRIPES_RANGE`
    pub const STRIPES_RANGE: u64 = 1 << 7;
    /// `BTRFS_BALANCE_ARGS_CONVERT`
    pub const CONVERT: u64 = 1 << 8;
    /// `BTRFS_BALANCE_ARGS_SOFT`
    pub const SOFT: u64 = 1 << 9;
    /// `BTRFS_BALANCE_ARGS_USAGE_RANGE`
    pub const USAGE_RANGE: u64 = 1 << 10;
    /// `BTRFS_BALANCE_ARGS_MASK`
    pub const MASK: u64 = PROFILES
        | USAGE
        | DEVID
        | DRANGE
        | VRANGE
        | LIMIT
        | LIMIT_RANGE
        | STRIPES_RANGE
        | USAGE_RANGE;
}

/// `btrfs_dev_replace_item`
pub mod dev_replace {
    /// `BTRFS_DEV_REPLACE_ITEM_CONT_READING_FROM_SRCDEV_MODE_ALWAYS`
    pub const CONT_READING_FROM_SRCDEV_MODE_ALWAYS: u64 = 0;
    /// `BTRFS_DEV_REPLACE_ITEM_CONT_READING_FROM_SRCDEV_MODE_AVOID`
    pub const CONT_READING_FROM_SRCDEV_MODE_AVOID: u64 = 1;
    /// `BTRFS_IOCTL_DEV_REPLACE_STATE_NEVER_STARTED`
    pub const STATE_NEVER_STARTED: u64 = 0;
    /// `BTRFS_IOCTL_DEV_REPLACE_STATE_STARTED`
    pub const STATE_STARTED: u64 = 1;
    /// `BTRFS_IOCTL_DEV_REPLACE_STATE_FINISHED`
    pub const STATE_FINISHED: u64 = 2;
    /// `BTRFS_IOCTL_DEV_REPLACE_STATE_CANCELED`
    pub const STATE_CANCELED: u64 = 3;
    /// `BTRFS_IOCTL_DEV_REPLACE_STATE_SUSPENDED`
    pub const STATE_SUSPENDED: u64 = 4;
}

/// Indexes into `btrfs_dev_stats_item.values`
pub mod dev_stat {
    /// `BTRFS_DEV_STAT_WRITE_ERRS`
    pub const WRITE_ERRS: usize = 0;
    /// `BTRFS_DEV_STAT_READ_ERRS`
    pub const READ_ERRS: usize = 1;
    /// `BTRFS_DEV_STAT_FLUSH_ERRS`
    pub const FLUSH_ERRS: usize = 2;
    /// `BTRFS_DEV_STAT_CORRUPTION_ERRS`
    pub const CORRUPTION_ERRS: usize = 3;
    /// `BTRFS_DEV_STAT_GENERATION_ERRS`
    pub const GENERATION_ERRS: usize = 4;
}

/// Offset of the primary superblock (`BTRFS_SUPER_INFO_OFFSET`, `ctree.h`).
pub const SUPER_INFO_OFFSET: u64 = SZ_64K as u64;
/// Size of the superblock (`BTRFS_SUPER_INFO_SIZE`, `ctree.h`).
pub const SUPER_INFO_SIZE: usize = SZ_4K;
/// Number of superblock copies (`BTRFS_SUPER_MIRROR_MAX`, `disk-io.h`).
pub const SUPER_MIRROR_MAX: usize = 3;
/// Mirror spacing shift (`BTRFS_SUPER_MIRROR_SHIFT`, `disk-io.h`).
pub const SUPER_MIRROR_SHIFT: u32 = 12;

/// Offset of superblock copy `mirror` (`btrfs_sb_offset()`).
pub const fn super_offset(mirror: usize) -> u64 {
    if mirror == 0 {
        SUPER_INFO_OFFSET
    } else {
        (SZ_16K as u64) << (SUPER_MIRROR_SHIFT * mirror as u32)
    }
}
