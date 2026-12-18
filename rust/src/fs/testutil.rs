//! Test data: a device that has a superblock, a chunk tree and more blocks.

use std::path::PathBuf;

use crate::disk::consts::{block_group, csum_type, limits, objectid, super_offset};
use crate::disk::{csum, Chunk, DiskKey, Header, Item, KeyPtr, KeyType, Stripe};
use crate::fs::superblock::tests::{update_csum, valid_superblock};
use crate::sizes::*;
use zerocopy::{FromZeros, IntoBytes};

pub const NODESIZE: usize = SZ_16K;
pub const HEADER_SIZE: usize = size_of::<Header>();

/// The first chunk, of 1MiB. A logical address in it is on the device at the
/// same address, as in the chunk of data.
pub const SYSTEM_START: u64 = SZ_1M as u64;
pub const DATA_START: u64 = (2 * SZ_1M) as u64;
pub const CHUNK_ROOT: u64 = (SZ_1M + SZ_64K) as u64;

pub fn key(objectid: u64, key_type: KeyType, offset: u64) -> DiskKey {
    DiskKey {
        objectid: objectid.into(),
        r#type: key_type.0,
        offset: offset.into(),
    }
}

fn finish_block(buf: &mut [u8]) {
    let csum = csum::compute(csum_type::CRC32, &buf[limits::CSUM_SIZE..]).unwrap();
    buf[..limits::CSUM_SIZE].copy_from_slice(&csum);
}

fn block_with_header(bytenr: u64, level: u8, generation: u64, nritems: usize) -> Vec<u8> {
    let mut header = Header::new_zeroed();
    header.bytenr = bytenr.into();
    header.fsid = [0x11; 16];
    header.generation = generation.into();
    header.owner = objectid::CHUNK_TREE.into();
    header.nritems = (nritems as u32).into();
    header.level = level;

    let mut buf = vec![0u8; NODESIZE];
    buf[..HEADER_SIZE].copy_from_slice(header.as_bytes());
    buf
}

/// A leaf with the items, with a valid checksum.
pub fn leaf(bytenr: u64, generation: u64, items: &[(DiskKey, Vec<u8>)]) -> Vec<u8> {
    let mut buf = block_with_header(bytenr, 0, generation, items.len());
    let mut data_end = NODESIZE - HEADER_SIZE;
    for (i, (key, data)) in items.iter().enumerate() {
        data_end -= data.len();
        let item = Item {
            key: *key,
            offset: (data_end as u32).into(),
            size: (data.len() as u32).into(),
        };
        let at = HEADER_SIZE + i * size_of::<Item>();
        buf[at..at + size_of::<Item>()].copy_from_slice(item.as_bytes());
        buf[HEADER_SIZE + data_end..][..data.len()].copy_from_slice(data);
    }
    finish_block(&mut buf);
    buf
}

/// A node with pointers to other blocks, with a valid checksum.
pub fn node(bytenr: u64, level: u8, generation: u64, ptrs: &[(DiskKey, u64, u64)]) -> Vec<u8> {
    let mut buf = block_with_header(bytenr, level, generation, ptrs.len());
    for (i, (key, blockptr, ptr_gen)) in ptrs.iter().enumerate() {
        let ptr = KeyPtr {
            key: *key,
            blockptr: (*blockptr).into(),
            generation: (*ptr_gen).into(),
        };
        let at = HEADER_SIZE + i * size_of::<KeyPtr>();
        buf[at..at + size_of::<KeyPtr>()].copy_from_slice(ptr.as_bytes());
    }
    finish_block(&mut buf);
    buf
}

/// A chunk item for a chunk of 1MiB with single replication.
pub fn chunk_item(flags: u64, start: u64) -> Vec<u8> {
    let mut chunk = Chunk::new_zeroed();
    chunk.length = (SZ_1M as u64).into();
    chunk.stripe_len = (SZ_64K as u64).into();
    chunk.r#type = flags.into();
    chunk.sector_size = (SZ_4K as u32).into();
    chunk.num_stripes = 1.into();
    chunk.sub_stripes = 1.into();

    let mut stripe = Stripe::new_zeroed();
    stripe.devid = 1.into();
    stripe.offset = start.into();
    [chunk.as_bytes(), stripe.as_bytes()].concat()
}

pub fn chunk_key(start: u64) -> DiskKey {
    key(objectid::FIRST_CHUNK_TREE, KeyType::CHUNK_ITEM, start)
}

/// The chunk tree: a leaf with the system chunk and the data chunk.
pub fn chunk_tree_leaf() -> Vec<u8> {
    leaf(
        CHUNK_ROOT,
        5,
        &[
            (
                chunk_key(SYSTEM_START),
                chunk_item(block_group::SYSTEM, SYSTEM_START),
            ),
            (
                chunk_key(DATA_START),
                chunk_item(block_group::DATA, DATA_START),
            ),
        ],
    )
}

/// A device of 3MiB, with the superblock which has the system chunk, the chunk
/// tree, and the `blocks` at their addresses. The root of the root tree is
/// `tree_root`: the address and the level.
pub fn device_image(tree_root: (u64, u8), blocks: &[(u64, Vec<u8>)]) -> Vec<u8> {
    let mut sb = valid_superblock();
    sb.chunk_root = CHUNK_ROOT.into();
    sb.chunk_root_generation = 5.into();
    sb.root = tree_root.0.into();
    sb.root_level = tree_root.1;
    sb.generation = 6.into();
    sb.dev_item.devid = 1.into();

    let array = [
        chunk_key(SYSTEM_START).as_bytes(),
        &chunk_item(block_group::SYSTEM, SYSTEM_START),
    ]
    .concat();
    assert_eq!(array.len(), sb.sys_chunk_array_size.get() as usize);
    sb.sys_chunk_array[..array.len()].copy_from_slice(&array);
    update_csum(&mut sb);

    let mut image = vec![0u8; 3 * SZ_1M];
    image[super_offset(0) as usize..][..SZ_4K].copy_from_slice(sb.as_bytes());
    image[CHUNK_ROOT as usize..][..NODESIZE].copy_from_slice(&chunk_tree_leaf());
    for (bytenr, block) in blocks {
        image[*bytenr as usize..][..block.len()].copy_from_slice(block);
    }
    image
}

/// A device in a file, which is removed on drop.
pub struct TestDevice(pub PathBuf);

impl TestDevice {
    pub fn new(name: &str, image: &[u8]) -> TestDevice {
        let path = std::env::temp_dir().join(format!("btrfs-rs-{}-{name}.img", std::process::id()));
        std::fs::write(&path, image).unwrap();
        TestDevice(path)
    }
}

impl Drop for TestDevice {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
