//! Reading a btrfs filesystem, on top of [`crate::disk`].
//!
//! [`Fs::open()`] is what `open_ctree()` is in the C code.

pub mod device;
pub mod error;
pub mod root;
pub mod search;
pub mod superblock;
#[cfg(test)]
pub mod testutil;
pub mod tree_block;
pub mod volumes;

pub use error::{Error, Result};
pub use root::find_root;
pub use search::{next_item, path_item, prev_item, search_slot, Path, PathEntry};

use std::path::Path as FilePath;

use crate::disk::block::{self, item_data, View};
use crate::disk::consts::{incompat, objectid, super_offset};
use crate::disk::{Key, KeyType, SuperBlock};

use crate::fs::device::{open_device, scan_devices, Device};
use crate::fs::superblock::check_compatibility;
use crate::fs::tree_block::{read_tree_block, Check};
use crate::fs::volumes::{parse_chunk, read_sys_array, ChunkMap};

/// The root of a tree (mirrors C `struct btrfs_root`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Root {
    pub key: Key,
    pub bytenr: u64,
    pub level: u8,
    pub generation: u64,
}

/// An opened filesystem, with its devices, the mapping of the logical
/// addresses, and the superblock.
pub struct Fs {
    pub superblock: Box<SuperBlock>,
    pub devices: Vec<Device>,
    pub chunks: ChunkMap,
    pub sectorsize: u32,
    pub nodesize: u32,
    pub csum_type: u16,
    pub csum_size: usize,
    /// The fsid in the header of the tree blocks, which is the metadata uuid
    /// if the filesystem has one.
    pub metadata_fsid: [u8; 16],
    pub tree_root: Root,
    pub chunk_root: Root,
}

impl Fs {
    /// Open the filesystem of `device`, with the primary superblock of it.
    /// If the filesystem has multiple devices, scans for the other devices
    /// using `libblkid`.
    pub fn open(device: &FilePath) -> Result<Fs> {
        let sb_bytenr = super_offset(0);
        let (first, superblock) = open_device(device, sb_bytenr)?;
        check_compatibility(&superblock)?;

        let mut devices = vec![first];
        if superblock.num_devices.get() > 1 {
            scan_devices(device, &superblock, &mut devices);
        }

        let sectorsize = superblock.sectorsize.get();
        let csum_type = superblock.csum_type.get();
        let csum_size = crate::disk::csum::info(csum_type).map_or(0, |info| info.size);
        let metadata_fsid = if superblock.incompat_flags.get() & incompat::METADATA_UUID != 0 {
            superblock.metadata_uuid
        } else {
            superblock.fsid
        };
        let mixed = superblock.incompat_flags.get() & incompat::MIXED_GROUPS != 0;

        let chunks = read_sys_array(&superblock, sectorsize, mixed)?;
        let tree_root = Root {
            key: Key {
                objectid: objectid::ROOT_TREE,
                r#type: KeyType::ROOT_ITEM,
                offset: 0,
            },
            bytenr: superblock.root.get(),
            level: superblock.root_level,
            generation: superblock.generation.get(),
        };
        let chunk_root = Root {
            key: Key {
                objectid: objectid::CHUNK_TREE,
                r#type: KeyType::ROOT_ITEM,
                offset: 0,
            },
            bytenr: superblock.chunk_root.get(),
            level: superblock.chunk_root_level,
            generation: superblock.chunk_root_generation.get(),
        };

        let mut fs = Fs {
            nodesize: superblock.nodesize.get(),
            superblock,
            devices,
            chunks,
            sectorsize,
            csum_type,
            csum_size,
            metadata_fsid,
            tree_root,
            chunk_root,
        };
        read_chunk_tree(&mut fs, mixed)?;
        Ok(fs)
    }

    pub fn device(&self, devid: u64) -> Option<&Device> {
        self.devices.iter().find(|device| device.devid == devid)
    }
}

/// Read every chunk item of the tree at `bytenr`, and insert it into `fs.chunks`.
/// For now we do not have a good way to search tree, so here we go through all
/// items in the chunk tree.
fn collect_chunks(fs: &mut Fs, bytenr: u64, check: &Check, mixed: bool) -> Result<()> {
    let buf = read_tree_block(fs, bytenr, check)?;

    let view = match block::parse_block(&buf) {
        Ok(view) => view,
        Err(e) => return Err(Error::Corrupt(format!("bad tree block {bytenr}, {e}"))),
    };
    match view {
        View::Leaf {
            items: leaf_items,
            data,
            ..
        } => {
            for item in leaf_items {
                let key = Key::from(&item.key);
                if key.objectid == objectid::FIRST_CHUNK_TREE && key.r#type == KeyType::CHUNK_ITEM {
                    let data = match item_data(data, item) {
                        Ok(data) => data,
                        Err(e) => {
                            return Err(Error::Corrupt(format!("bad tree block {bytenr}, {e}")));
                        }
                    };
                    let entry = parse_chunk(key.offset, data, fs.sectorsize, mixed)?;
                    fs.chunks.insert(entry);
                }
            }
        }
        View::Node { header, ptrs } => {
            // The level is checked by `read_tree_block()`, so it goes down
            // to the leaves
            for ptr in ptrs {
                let child = Check {
                    level: Some(header.level - 1),
                    generation: Some(ptr.generation.get()),
                };
                collect_chunks(fs, ptr.blockptr.get(), &child, mixed)?;
            }
        }
    }
    Ok(())
}

/// Add the chunks of the chunk tree to the ones of the superblock, see
/// `btrfs_read_chunk_tree()`.
fn read_chunk_tree(fs: &mut Fs, mixed: bool) -> Result<()> {
    let root = fs.chunk_root;
    let check = Check {
        level: Some(root.level),
        generation: Some(root.generation),
    };
    if let Err(e) = collect_chunks(fs, root.bytenr, &check, mixed) {
        return Err(Error::Corrupt(format!("cannot read the chunk tree: {e}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk::consts::{block_group, csum_type, limits};
    use crate::disk::{csum, Chunk, DiskKey, Header, Item, Stripe};
    use crate::fs::superblock::tests::{update_csum, valid_superblock};
    use crate::sizes::*;
    use std::path::PathBuf;
    use zerocopy::{FromZeros, IntoBytes};

    const SYSTEM_START: u64 = 0x100000;
    const CHUNK_ROOT: u64 = 0x110000;
    const DATA_START: u64 = 0x200000;
    const NODESIZE: usize = SZ_16K;
    const HEADER_SIZE: usize = size_of::<Header>();

    /// A chunk of 1MiB, which is on the device at the same address.
    fn chunk_item(flags: u64, start: u64) -> Vec<u8> {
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

    fn chunk_key(start: u64) -> DiskKey {
        DiskKey {
            objectid: objectid::FIRST_CHUNK_TREE.into(),
            r#type: KeyType::CHUNK_ITEM.0,
            offset: start.into(),
        }
    }

    /// The chunk tree: a leaf with the system chunk and a data chunk.
    fn chunk_tree_leaf() -> Vec<u8> {
        let chunks = [
            (SYSTEM_START, chunk_item(block_group::SYSTEM, SYSTEM_START)),
            (DATA_START, chunk_item(block_group::DATA, DATA_START)),
        ];

        let mut header = Header::new_zeroed();
        header.bytenr = CHUNK_ROOT.into();
        header.fsid = [0x11; 16];
        header.generation = 5.into();
        header.owner = objectid::CHUNK_TREE.into();
        header.nritems = (chunks.len() as u32).into();

        let mut buf = vec![0u8; NODESIZE];
        buf[..HEADER_SIZE].copy_from_slice(header.as_bytes());
        let mut data_end = NODESIZE - HEADER_SIZE;
        for (i, (start, data)) in chunks.iter().enumerate() {
            data_end -= data.len();
            let item = Item {
                key: chunk_key(*start),
                offset: (data_end as u32).into(),
                size: (data.len() as u32).into(),
            };
            let at = HEADER_SIZE + i * size_of::<Item>();
            buf[at..at + size_of::<Item>()].copy_from_slice(item.as_bytes());
            buf[HEADER_SIZE + data_end..][..data.len()].copy_from_slice(data);
        }
        let csum = csum::compute(csum_type::CRC32, &buf[limits::CSUM_SIZE..]).unwrap();
        buf[..limits::CSUM_SIZE].copy_from_slice(&csum);
        buf
    }

    /// A device of 3MiB with a chunk tree, and the superblock with the system
    /// chunk in its array.
    fn device_image() -> Vec<u8> {
        let mut sb = valid_superblock();
        sb.chunk_root = CHUNK_ROOT.into();
        sb.chunk_root_generation = 5.into();
        sb.root = 0x120000.into();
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
        image
    }

    struct TestDevice(PathBuf);

    impl TestDevice {
        fn new(name: &str, image: &[u8]) -> TestDevice {
            let path =
                std::env::temp_dir().join(format!("btrfs-fs-{}-{name}.img", std::process::id()));
            std::fs::write(&path, image).unwrap();
            TestDevice(path)
        }
    }

    impl Drop for TestDevice {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    #[test]
    fn open_reads_the_chunk_tree() {
        let device = TestDevice::new("open", &device_image());
        let fs = Fs::open(&device.0).unwrap();

        assert_eq!(fs.chunks.len(), 2);
        assert_eq!(
            fs.chunks.lookup(SYSTEM_START).unwrap().flags,
            block_group::SYSTEM
        );
        assert_eq!(
            fs.chunks.lookup(DATA_START + (SZ_4K as u64)).unwrap().flags,
            block_group::DATA
        );
        assert!(fs.chunks.lookup(DATA_START + (SZ_1M as u64)).is_none());
        assert_eq!(fs.tree_root.generation, 6);
        assert_eq!(fs.chunk_root.bytenr, CHUNK_ROOT);
    }

    #[test]
    fn tree_blocks_are_checked() {
        let device = TestDevice::new("check", &device_image());
        let fs = Fs::open(&device.0).unwrap();

        let good = Check {
            level: Some(0),
            generation: Some(5),
        };
        assert_eq!(
            read_tree_block(&fs, CHUNK_ROOT, &good).unwrap().len(),
            NODESIZE
        );
        assert!(read_tree_block(&fs, CHUNK_ROOT, &Check::default()).is_ok());

        let wrong_generation = Check {
            generation: Some(4),
            ..good
        };
        assert!(read_tree_block(&fs, CHUNK_ROOT, &wrong_generation).is_err());
        let wrong_level = Check {
            level: Some(1),
            ..good
        };
        assert!(read_tree_block(&fs, CHUNK_ROOT, &wrong_level).is_err());

        // Not aligned, not in a chunk, and not a tree block
        assert!(read_tree_block(&fs, CHUNK_ROOT + 1, &good).is_err());
        assert!(read_tree_block(&fs, 0x500000, &good).is_err());
        assert!(read_tree_block(&fs, DATA_START, &good).is_err());
    }

    #[test]
    fn damaged_chunk_tree_fails_to_open() {
        let mut image = device_image();
        image[CHUNK_ROOT as usize + 100] ^= 1;
        let device = TestDevice::new("damaged", &image);
        assert!(matches!(
            Fs::open(&device.0),
            Err(Error::Corrupt(msg)) if msg.contains("checksum verify failed")
        ));
    }
}
