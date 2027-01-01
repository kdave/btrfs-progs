//! On-disk structures of `kernel-shared/uapi/btrfs_tree.h`, in header order.

use crate::disk::consts::limits;
use crate::disk::{Le16, Le32, Le64};
use crate::sizes::*;
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

/// `btrfs_disk_key`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct DiskKey {
    pub objectid: Le64,
    pub r#type: u8,
    pub offset: Le64,
}
const _: () = assert!(size_of::<DiskKey>() == 17);

/// `btrfs_header`, at the start of every tree block.
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct Header {
    pub csum: [u8; limits::CSUM_SIZE],
    pub fsid: [u8; limits::FSID_SIZE],
    pub bytenr: Le64,
    pub flags: Le64,
    pub chunk_tree_uuid: [u8; limits::UUID_SIZE],
    pub generation: Le64,
    pub owner: Le64,
    pub nritems: Le32,
    pub level: u8,
}
const _: () = assert!(size_of::<Header>() == 101);

/// `btrfs_root_backup`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct RootBackup {
    pub tree_root: Le64,
    pub tree_root_gen: Le64,
    pub chunk_root: Le64,
    pub chunk_root_gen: Le64,
    pub extent_root: Le64,
    pub extent_root_gen: Le64,
    pub fs_root: Le64,
    pub fs_root_gen: Le64,
    pub dev_root: Le64,
    pub dev_root_gen: Le64,
    pub csum_root: Le64,
    pub csum_root_gen: Le64,
    pub total_bytes: Le64,
    pub bytes_used: Le64,
    pub num_devices: Le64,
    pub unused_64: [Le64; 4],
    pub tree_root_level: u8,
    pub chunk_root_level: u8,
    pub extent_root_level: u8,
    pub fs_root_level: u8,
    pub dev_root_level: u8,
    pub csum_root_level: u8,
    pub unused_8: [u8; 10],
}
const _: () = assert!(size_of::<RootBackup>() == 168);

/// `btrfs_item`, a leaf entry. `offset` is relative to the end of the
/// header.
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct Item {
    pub key: DiskKey,
    pub offset: Le32,
    pub size: Le32,
}
const _: () = assert!(size_of::<Item>() == 25);

/// `btrfs_key_ptr`, a node entry.
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct KeyPtr {
    pub key: DiskKey,
    pub blockptr: Le64,
    pub generation: Le64,
}
const _: () = assert!(size_of::<KeyPtr>() == 33);

/// `btrfs_dev_item`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct DevItem {
    pub devid: Le64,
    pub total_bytes: Le64,
    pub bytes_used: Le64,
    pub io_align: Le32,
    pub io_width: Le32,
    pub sector_size: Le32,
    pub r#type: Le64,
    pub generation: Le64,
    pub start_offset: Le64,
    pub dev_group: Le32,
    pub seek_speed: u8,
    pub bandwidth: u8,
    pub uuid: [u8; limits::UUID_SIZE],
    pub fsid: [u8; limits::UUID_SIZE],
}
const _: () = assert!(size_of::<DevItem>() == 98);

/// `btrfs_stripe`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct Stripe {
    pub devid: Le64,
    pub offset: Le64,
    pub dev_uuid: [u8; limits::UUID_SIZE],
}
const _: () = assert!(size_of::<Stripe>() == 32);

/// `btrfs_chunk` item header. `num_stripes` [`Stripe`]s follow in the item payload.
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct Chunk {
    pub length: Le64,
    pub owner: Le64,
    pub stripe_len: Le64,
    pub r#type: Le64,
    pub io_align: Le32,
    pub io_width: Le32,
    pub sector_size: Le32,
    pub num_stripes: Le16,
    pub sub_stripes: Le16,
}
const _: () = assert!(size_of::<Chunk>() == 48);

/// `btrfs_super_block`, 4096 bytes.
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct SuperBlock {
    pub csum: [u8; limits::CSUM_SIZE],
    pub fsid: [u8; limits::FSID_SIZE],
    pub bytenr: Le64,
    pub flags: Le64,
    pub magic: Le64,
    pub generation: Le64,
    pub root: Le64,
    pub chunk_root: Le64,
    pub log_root: Le64,
    pub __unused_log_root_transid: Le64,
    pub total_bytes: Le64,
    pub bytes_used: Le64,
    pub root_dir_objectid: Le64,
    pub num_devices: Le64,
    pub sectorsize: Le32,
    pub nodesize: Le32,
    pub __unused_leafsize: Le32,
    pub stripesize: Le32,
    pub sys_chunk_array_size: Le32,
    pub chunk_root_generation: Le64,
    pub compat_flags: Le64,
    pub compat_ro_flags: Le64,
    pub incompat_flags: Le64,
    pub csum_type: Le16,
    pub root_level: u8,
    pub chunk_root_level: u8,
    pub log_root_level: u8,
    pub dev_item: DevItem,
    pub label: [u8; limits::LABEL_SIZE],
    pub cache_generation: Le64,
    pub uuid_tree_generation: Le64,
    pub metadata_uuid: [u8; limits::FSID_SIZE],
    pub nr_global_roots: Le64,
    pub remap_root: Le64,
    pub remap_root_generation: Le64,
    pub remap_root_level: u8,
    pub reserved: [u8; 199],
    pub sys_chunk_array: [u8; limits::SYSTEM_CHUNK_ARRAY_SIZE],
    pub super_roots: [RootBackup; limits::NUM_BACKUP_ROOTS],
    pub padding: [u8; 565],
}
const _: () = assert!(size_of::<SuperBlock>() == SZ_4K);

/// `btrfs_free_space_entry`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct FreeSpaceEntry {
    pub offset: Le64,
    pub bytes: Le64,
    pub r#type: u8,
}
const _: () = assert!(size_of::<FreeSpaceEntry>() == 17);

/// `btrfs_free_space_header`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct FreeSpaceHeader {
    pub location: DiskKey,
    pub generation: Le64,
    pub num_entries: Le64,
    pub num_bitmaps: Le64,
}
const _: () = assert!(size_of::<FreeSpaceHeader>() == 41);

/// `btrfs_raid_stride`, the element of a `btrfs_stripe_extent`.
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct RaidStride {
    pub devid: Le64,
    pub physical: Le64,
}
const _: () = assert!(size_of::<RaidStride>() == 16);

/// `btrfs_extent_item`, inline refs follow.
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct ExtentItem {
    pub refs: Le64,
    pub generation: Le64,
    pub flags: Le64,
}
const _: () = assert!(size_of::<ExtentItem>() == 24);

/// `btrfs_extent_item_v0`, obsolete.
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct ExtentItemV0 {
    pub refs: Le32,
}
const _: () = assert!(size_of::<ExtentItemV0>() == 4);

/// `btrfs_tree_block_info`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct TreeBlockInfo {
    pub key: DiskKey,
    pub level: u8,
}
const _: () = assert!(size_of::<TreeBlockInfo>() == 18);

/// `btrfs_extent_data_ref`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct ExtentDataRef {
    pub root: Le64,
    pub objectid: Le64,
    pub offset: Le64,
    pub count: Le32,
}
const _: () = assert!(size_of::<ExtentDataRef>() == 28);

/// `btrfs_shared_data_ref`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct SharedDataRef {
    pub count: Le32,
}
const _: () = assert!(size_of::<SharedDataRef>() == 4);

/// `btrfs_extent_owner_ref`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct ExtentOwnerRef {
    pub root_id: Le64,
}
const _: () = assert!(size_of::<ExtentOwnerRef>() == 8);

/// `btrfs_extent_inline_ref`. For `EXTENT_DATA_REF` the offset field is
/// the start of a [`ExtentDataRef`] instead.
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct ExtentInlineRef {
    pub r#type: u8,
    pub offset: Le64,
}
const _: () = assert!(size_of::<ExtentInlineRef>() == 9);

/// `btrfs_dev_extent`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct DevExtent {
    pub chunk_tree: Le64,
    pub chunk_objectid: Le64,
    pub chunk_offset: Le64,
    pub length: Le64,
    pub chunk_tree_uuid: [u8; limits::UUID_SIZE],
}
const _: () = assert!(size_of::<DevExtent>() == 48);

/// `btrfs_inode_ref`, `name_len` bytes of name follow.
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct InodeRef {
    pub index: Le64,
    pub name_len: Le16,
}
const _: () = assert!(size_of::<InodeRef>() == 10);

/// `btrfs_inode_extref`, `name_len` bytes of name follow.
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct InodeExtref {
    pub parent_objectid: Le64,
    pub index: Le64,
    pub name_len: Le16,
}
const _: () = assert!(size_of::<InodeExtref>() == 18);

/// `btrfs_timespec`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct Timespec {
    pub sec: Le64,
    pub nsec: Le32,
}
const _: () = assert!(size_of::<Timespec>() == 12);

/// `btrfs_inode_item`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct InodeItem {
    pub generation: Le64,
    pub transid: Le64,
    pub size: Le64,
    pub nbytes: Le64,
    pub block_group: Le64,
    pub nlink: Le32,
    pub uid: Le32,
    pub gid: Le32,
    pub mode: Le32,
    pub rdev: Le64,
    pub flags: Le64,
    pub sequence: Le64,
    pub reserved: [Le64; 4],
    pub atime: Timespec,
    pub ctime: Timespec,
    pub mtime: Timespec,
    pub otime: Timespec,
}
const _: () = assert!(size_of::<InodeItem>() == 160);

/// `btrfs_dir_log_item`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct DirLogItem {
    pub end: Le64,
}
const _: () = assert!(size_of::<DirLogItem>() == 8);

/// `btrfs_dir_item`, `name_len` bytes of name and `data_len` bytes of data
/// follow.
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct DirItem {
    pub location: DiskKey,
    pub transid: Le64,
    pub data_len: Le16,
    pub name_len: Le16,
    pub r#type: u8,
}
const _: () = assert!(size_of::<DirItem>() == 30);

/// `btrfs_root_item`. Items written before `generation_v2` was introduced
/// end right before that field.
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct RootItem {
    pub inode: InodeItem,
    pub generation: Le64,
    pub root_dirid: Le64,
    pub bytenr: Le64,
    pub byte_limit: Le64,
    pub bytes_used: Le64,
    pub last_snapshot: Le64,
    pub flags: Le64,
    pub refs: Le32,
    pub drop_progress: DiskKey,
    pub drop_level: u8,
    pub level: u8,
    pub generation_v2: Le64,
    pub uuid: [u8; limits::UUID_SIZE],
    pub parent_uuid: [u8; limits::UUID_SIZE],
    pub received_uuid: [u8; limits::UUID_SIZE],
    pub ctransid: Le64,
    pub otransid: Le64,
    pub stransid: Le64,
    pub rtransid: Le64,
    pub ctime: Timespec,
    pub otime: Timespec,
    pub stime: Timespec,
    pub rtime: Timespec,
    pub reserved: [Le64; 8],
}
const _: () = assert!(size_of::<RootItem>() == 439);

/// `btrfs_root_ref`, `name_len` bytes of name follow.
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct RootRef {
    pub dirid: Le64,
    pub sequence: Le64,
    pub name_len: Le16,
}
const _: () = assert!(size_of::<RootRef>() == 18);

/// `btrfs_disk_balance_args`. `usage` and `limit` are unions in C: the
/// same 8 bytes are also `usage_min`/`usage_max` and
/// `limit_min`/`limit_max`, see the accessors.
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct DiskBalanceArgs {
    pub profiles: Le64,
    pub usage: Le64,
    pub devid: Le64,
    pub pstart: Le64,
    pub pend: Le64,
    pub vstart: Le64,
    pub vend: Le64,
    pub target: Le64,
    pub flags: Le64,
    pub limit: Le64,
    pub stripes_min: Le32,
    pub stripes_max: Le32,
    pub unused: [Le64; 6],
}
const _: () = assert!(size_of::<DiskBalanceArgs>() == 136);

/// `btrfs_balance_item`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct BalanceItem {
    pub flags: Le64,
    pub data: DiskBalanceArgs,
    pub meta: DiskBalanceArgs,
    pub sys: DiskBalanceArgs,
    pub unused: [Le64; 4],
}
const _: () = assert!(size_of::<BalanceItem>() == 448);

/// `btrfs_file_extent_item`. For inline extents the data starts at
/// `disk_bytenr`.
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct FileExtentItem {
    pub generation: Le64,
    pub ram_bytes: Le64,
    pub compression: u8,
    pub encryption: u8,
    pub other_encoding: Le16,
    pub r#type: u8,
    pub disk_bytenr: Le64,
    pub disk_num_bytes: Le64,
    pub offset: Le64,
    pub num_bytes: Le64,
}
const _: () = assert!(size_of::<FileExtentItem>() == 53);

/// `btrfs_csum_item`, the first byte of a checksum array.
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct CsumItem {
    pub csum: u8,
}
const _: () = assert!(size_of::<CsumItem>() == 1);

/// `btrfs_dev_stats_item`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct DevStatsItem {
    pub values: [Le64; limits::DEV_STAT_VALUES_MAX],
}
const _: () = assert!(size_of::<DevStatsItem>() == 40);

/// `btrfs_dev_replace_item`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct DevReplaceItem {
    pub src_devid: Le64,
    pub cursor_left: Le64,
    pub cursor_right: Le64,
    pub cont_reading_from_srcdev_mode: Le64,
    pub replace_state: Le64,
    pub time_started: Le64,
    pub time_stopped: Le64,
    pub num_write_errors: Le64,
    pub num_uncorrectable_read_errors: Le64,
}
const _: () = assert!(size_of::<DevReplaceItem>() == 72);

/// `btrfs_block_group_item`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct BlockGroupItem {
    pub used: Le64,
    pub chunk_objectid: Le64,
    pub flags: Le64,
}
const _: () = assert!(size_of::<BlockGroupItem>() == 24);

/// `btrfs_block_group_item_v2`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct BlockGroupItemV2 {
    pub used: Le64,
    pub chunk_objectid: Le64,
    pub flags: Le64,
    pub remap_bytes: Le64,
    pub identity_remap_count: Le32,
}
const _: () = assert!(size_of::<BlockGroupItemV2>() == 36);

/// `btrfs_free_space_info`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct FreeSpaceInfo {
    pub extent_count: Le32,
    pub flags: Le32,
}
const _: () = assert!(size_of::<FreeSpaceInfo>() == 8);

/// `btrfs_qgroup_status_item`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct QgroupStatusItem {
    pub version: Le64,
    pub generation: Le64,
    pub flags: Le64,
    pub rescan: Le64,
    pub enable_gen: Le64,
}
const _: () = assert!(size_of::<QgroupStatusItem>() == 40);

/// `btrfs_qgroup_info_item`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct QgroupInfoItem {
    pub generation: Le64,
    pub rfer: Le64,
    pub rfer_cmpr: Le64,
    pub excl: Le64,
    pub excl_cmpr: Le64,
}
const _: () = assert!(size_of::<QgroupInfoItem>() == 40);

/// `btrfs_qgroup_limit_item`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct QgroupLimitItem {
    pub flags: Le64,
    pub max_rfer: Le64,
    pub max_excl: Le64,
    pub rsv_rfer: Le64,
    pub rsv_excl: Le64,
}
const _: () = assert!(size_of::<QgroupLimitItem>() == 40);

/// `btrfs_verity_descriptor_item`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct VerityDescriptorItem {
    pub size: Le64,
    pub reserved: [Le64; 2],
    pub encryption: u8,
}
const _: () = assert!(size_of::<VerityDescriptorItem>() == 25);

/// `btrfs_remap_item`
#[derive(
    Debug, Clone, Copy, PartialEq, FromBytes, IntoBytes, KnownLayout, Immutable, Unaligned,
)]
#[repr(C)]
pub struct RemapItem {
    pub address: Le64,
}
const _: () = assert!(size_of::<RemapItem>() == 8);

impl DiskBalanceArgs {
    pub fn usage_min(&self) -> u32 {
        self.usage.get() as u32
    }

    pub fn usage_max(&self) -> u32 {
        (self.usage.get() >> 32) as u32
    }

    pub fn limit_min(&self) -> u32 {
        self.limit.get() as u32
    }

    pub fn limit_max(&self) -> u32 {
        (self.limit.get() >> 32) as u32
    }
}

/// The item type of a key. A newtype rather than an enum so that unknown
/// values are preserved.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct KeyType(pub u8);

/// CPU-side key (`btrfs_key`). Fields are in tree order, so the derived `Ord`
/// is the key comparison.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Key {
    pub objectid: u64,
    pub r#type: KeyType,
    pub offset: u64,
}

impl From<&DiskKey> for Key {
    fn from(k: &DiskKey) -> Key {
        Key {
            objectid: k.objectid.get(),
            r#type: KeyType(k.r#type),
            offset: k.offset.get(),
        }
    }
}

impl From<&Key> for DiskKey {
    fn from(k: &Key) -> DiskKey {
        DiskKey {
            objectid: k.objectid.into(),
            r#type: k.r#type.0,
            offset: k.offset.into(),
        }
    }
}

/// Size of a root item without the fields from `generation_v2` on
/// (`btrfs_legacy_root_item_size()`).
pub const LEGACY_ROOT_ITEM_SIZE: usize = core::mem::offset_of!(RootItem, generation_v2);

/// The level of a qgroup id (`btrfs_qgroup_level()`).
pub const fn qgroup_level(qgroupid: u64) -> u16 {
    (qgroupid >> crate::disk::consts::qgroup::LEVEL_SHIFT) as u16
}

impl KeyType {
    /// `BTRFS_INODE_ITEM_KEY`
    pub const INODE_ITEM: KeyType = KeyType(1);
    /// `BTRFS_INODE_REF_KEY`
    pub const INODE_REF: KeyType = KeyType(12);
    /// `BTRFS_INODE_EXTREF_KEY`
    pub const INODE_EXTREF: KeyType = KeyType(13);
    /// `BTRFS_XATTR_ITEM_KEY`
    pub const XATTR_ITEM: KeyType = KeyType(24);
    /// `BTRFS_VERITY_DESC_ITEM_KEY`
    pub const VERITY_DESC_ITEM: KeyType = KeyType(36);
    /// `BTRFS_VERITY_MERKLE_ITEM_KEY`
    pub const VERITY_MERKLE_ITEM: KeyType = KeyType(37);
    /// `BTRFS_FSCRYPT_INODE_CTX_KEY`
    pub const FSCRYPT_INODE_CTX: KeyType = KeyType(41);
    /// `BTRFS_FSCRYPT_CTX_KEY`
    pub const FSCRYPT_CTX: KeyType = KeyType(42);
    /// `BTRFS_ORPHAN_ITEM_KEY`
    pub const ORPHAN_ITEM: KeyType = KeyType(48);
    /// `BTRFS_DIR_LOG_ITEM_KEY`
    pub const DIR_LOG_ITEM: KeyType = KeyType(60);
    /// `BTRFS_DIR_LOG_INDEX_KEY`
    pub const DIR_LOG_INDEX: KeyType = KeyType(72);
    /// `BTRFS_DIR_ITEM_KEY`
    pub const DIR_ITEM: KeyType = KeyType(84);
    /// `BTRFS_DIR_INDEX_KEY`
    pub const DIR_INDEX: KeyType = KeyType(96);
    /// `BTRFS_EXTENT_DATA_KEY`
    pub const EXTENT_DATA: KeyType = KeyType(108);
    /// `BTRFS_CSUM_ITEM_KEY`, defined in `kernel-shared/ctree.h`
    pub const CSUM_ITEM: KeyType = KeyType(120);
    /// `BTRFS_EXTENT_CSUM_KEY`
    pub const EXTENT_CSUM: KeyType = KeyType(128);
    /// `BTRFS_ROOT_ITEM_KEY`
    pub const ROOT_ITEM: KeyType = KeyType(132);
    /// `BTRFS_ROOT_BACKREF_KEY`
    pub const ROOT_BACKREF: KeyType = KeyType(144);
    /// `BTRFS_ROOT_REF_KEY`
    pub const ROOT_REF: KeyType = KeyType(156);
    /// `BTRFS_EXTENT_ITEM_KEY`
    pub const EXTENT_ITEM: KeyType = KeyType(168);
    /// `BTRFS_METADATA_ITEM_KEY`
    pub const METADATA_ITEM: KeyType = KeyType(169);
    /// `BTRFS_EXTENT_OWNER_REF_KEY`
    pub const EXTENT_OWNER_REF: KeyType = KeyType(172);
    /// `BTRFS_TREE_BLOCK_REF_KEY`
    pub const TREE_BLOCK_REF: KeyType = KeyType(176);
    /// `BTRFS_EXTENT_DATA_REF_KEY`
    pub const EXTENT_DATA_REF: KeyType = KeyType(178);
    /// `BTRFS_EXTENT_REF_V0_KEY`, defined in `kernel-shared/ctree.h`
    pub const EXTENT_REF_V0: KeyType = KeyType(180);
    /// `BTRFS_SHARED_BLOCK_REF_KEY`
    pub const SHARED_BLOCK_REF: KeyType = KeyType(182);
    /// `BTRFS_SHARED_DATA_REF_KEY`
    pub const SHARED_DATA_REF: KeyType = KeyType(184);
    /// `BTRFS_BLOCK_GROUP_ITEM_KEY`
    pub const BLOCK_GROUP_ITEM: KeyType = KeyType(192);
    /// `BTRFS_FREE_SPACE_INFO_KEY`
    pub const FREE_SPACE_INFO: KeyType = KeyType(198);
    /// `BTRFS_FREE_SPACE_EXTENT_KEY`
    pub const FREE_SPACE_EXTENT: KeyType = KeyType(199);
    /// `BTRFS_FREE_SPACE_BITMAP_KEY`
    pub const FREE_SPACE_BITMAP: KeyType = KeyType(200);
    /// `BTRFS_DEV_EXTENT_KEY`
    pub const DEV_EXTENT: KeyType = KeyType(204);
    /// `BTRFS_DEV_ITEM_KEY`
    pub const DEV_ITEM: KeyType = KeyType(216);
    /// `BTRFS_CHUNK_ITEM_KEY`
    pub const CHUNK_ITEM: KeyType = KeyType(228);
    /// `BTRFS_RAID_STRIPE_KEY`
    pub const RAID_STRIPE: KeyType = KeyType(230);
    /// `BTRFS_IDENTITY_REMAP_KEY`, defined in `kernel-shared/ctree.h`
    pub const IDENTITY_REMAP: KeyType = KeyType(234);
    /// `BTRFS_REMAP_KEY`, defined in `kernel-shared/ctree.h`
    pub const REMAP: KeyType = KeyType(235);
    /// `BTRFS_REMAP_BACKREF_KEY`, defined in `kernel-shared/ctree.h`
    pub const REMAP_BACKREF: KeyType = KeyType(236);
    /// `BTRFS_QGROUP_STATUS_KEY`
    pub const QGROUP_STATUS: KeyType = KeyType(240);
    /// `BTRFS_QGROUP_INFO_KEY`
    pub const QGROUP_INFO: KeyType = KeyType(242);
    /// `BTRFS_QGROUP_LIMIT_KEY`
    pub const QGROUP_LIMIT: KeyType = KeyType(244);
    /// `BTRFS_QGROUP_RELATION_KEY`
    pub const QGROUP_RELATION: KeyType = KeyType(246);
    /// `BTRFS_BALANCE_ITEM_KEY`
    pub const BALANCE_ITEM: KeyType = KeyType(248);
    /// `BTRFS_TEMPORARY_ITEM_KEY`
    pub const TEMPORARY_ITEM: KeyType = KeyType(248);
    /// `BTRFS_DEV_STATS_KEY`
    pub const DEV_STATS: KeyType = KeyType(249);
    /// `BTRFS_PERSISTENT_ITEM_KEY`
    pub const PERSISTENT_ITEM: KeyType = KeyType(249);
    /// `BTRFS_DEV_REPLACE_KEY`
    pub const DEV_REPLACE: KeyType = KeyType(250);
    /// `BTRFS_UUID_KEY_SUBVOL`
    pub const UUID_KEY_SUBVOL: KeyType = KeyType(251);
    /// `BTRFS_UUID_KEY_RECEIVED_SUBVOL`
    pub const UUID_KEY_RECEIVED_SUBVOL: KeyType = KeyType(252);
    /// `BTRFS_STRING_ITEM_KEY`
    pub const STRING_ITEM: KeyType = KeyType(253);
}
