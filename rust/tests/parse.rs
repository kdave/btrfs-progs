use btrfs_rs::disk::consts::{magic, objectid, super_offset, SUPER_INFO_OFFSET};
use btrfs_rs::disk::{
    DiskBalanceArgs, DiskKey, Header, Key, KeyType, RootItem, SuperBlock, LEGACY_ROOT_ITEM_SIZE,
};
use btrfs_rs::sizes::*;
use zerocopy::{FromBytes, FromZeros, IntoBytes};

#[test]
fn superblock_roundtrip() {
    let mut sb = SuperBlock::new_zeroed();
    sb.magic = magic::BTRFS.into();
    sb.nodesize = (SZ_16K as u32).into();
    sb.label[..4].copy_from_slice(b"test");
    sb.super_roots[3].tree_root_level = 2;

    let bytes = sb.as_bytes();
    assert_eq!(bytes.len(), SZ_4K);

    let parsed = SuperBlock::ref_from_bytes(bytes).unwrap();
    assert_eq!(parsed.magic.get(), magic::BTRFS);
    assert_eq!(parsed.nodesize.get(), SZ_16K as u32);
    assert_eq!(&parsed.label[..4], b"test");
    assert_eq!(parsed.super_roots[3].tree_root_level, 2);
    assert!(SuperBlock::ref_from_bytes(&bytes[..(SZ_4K - 1)]).is_err());
}

#[test]
fn parse_at_unaligned_offset() {
    let mut hdr = Header::new_zeroed();
    hdr.bytenr = 0x1234_5678_9abc.into();
    hdr.nritems = 7.into();

    let mut buf = vec![0u8; 1 + size_of::<Header>()];
    buf[1..].copy_from_slice(hdr.as_bytes());

    let parsed = Header::ref_from_bytes(&buf[1..]).unwrap();
    assert_eq!(parsed.bytenr.get(), 0x1234_5678_9abc);
    assert_eq!(parsed.nritems.get(), 7);
}

#[test]
fn key_order_and_conversion() {
    let a = Key {
        objectid: 5,
        r#type: KeyType::INODE_ITEM,
        offset: u64::MAX,
    };
    let b = Key {
        objectid: 5,
        r#type: KeyType::INODE_REF,
        offset: 0,
    };
    let c = Key {
        objectid: objectid::BALANCE,
        r#type: KeyType::TEMPORARY_ITEM,
        offset: 0,
    };
    assert!(a < b && b < c);

    let disk = DiskKey::from(&c);
    assert_eq!(disk.as_bytes().len(), 17);
    assert_eq!(Key::from(&disk), c);
    assert_eq!(KeyType::BALANCE_ITEM, KeyType::TEMPORARY_ITEM);
}

#[test]
fn legacy_root_item_is_a_prefix() {
    assert!(LEGACY_ROOT_ITEM_SIZE < size_of::<RootItem>());
    assert_eq!(LEGACY_ROOT_ITEM_SIZE, 239);
}

#[test]
fn balance_args_union_views() {
    let mut args = DiskBalanceArgs::new_zeroed();
    args.usage = (5u64 | (9u64 << 32)).into();
    args.limit = (7u64 | (11u64 << 32)).into();
    assert_eq!((args.usage_min(), args.usage_max()), (5, 9));
    assert_eq!((args.limit_min(), args.limit_max()), (7, 11));

    let bytes = args.as_bytes();
    assert_eq!(&bytes[8..16], &[5, 0, 0, 0, 9, 0, 0, 0]);
}

#[test]
fn superblock_copy_offsets() {
    assert_eq!(super_offset(0), SUPER_INFO_OFFSET);
    assert_eq!(super_offset(1), SZ_64M as u64);
    assert_eq!(super_offset(2), SZ_256G);
}
