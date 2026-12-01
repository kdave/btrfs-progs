//! `btrfs-rs inspect-internal dump-tree`, see `cmds/inspect-dump-tree.c`.

use std::io::{self, BufWriter, Write};
use std::path::PathBuf;

use btrfs_rs::disk::block;
use btrfs_rs::fs::tree_block::{read_tree_block, Check};
use btrfs_rs::fs::Fs;
use clap::Args as ClapArgs;

use super::{Failed, Result};
use crate::messages::error_flushing;
use crate::print_tree::print_tree;

#[derive(ClapArgs)]
#[command(override_usage = "btrfs-rs inspect-internal dump-tree [options] <device>")]
pub struct Args {
    /// specify block bytenr to dump (can be specified multiple times)
    #[arg(short = 'b', long = "block", action = clap::ArgAction::Append)]
    pub block: Vec<u64>,

    /// device to read
    pub device: PathBuf,
}

pub fn run(args: Args) -> Result {
    let mut out = BufWriter::new(io::stdout().lock());

    if args.block.is_empty() {
        error_flushing(
            &mut out,
            "dumping the whole tree is not supported yet; please specify -b <bytenr>",
        );
        return Err(Failed);
    }

    let fs = match Fs::open(&args.device) {
        Ok(fs) => fs,
        Err(e) => {
            error_flushing(
                &mut out,
                format!("unable to open {}: {e}", args.device.display()),
            );
            return Err(Failed);
        }
    };

    let mut blocks = args.block;
    blocks.sort_unstable();
    blocks.dedup();

    for bytenr in blocks {
        let buf = match read_tree_block(&fs, bytenr, &Check::default()) {
            Ok(buf) => buf,
            Err(e) => {
                error_flushing(
                    &mut out,
                    format!("failed to read tree block at {bytenr}: {e}"),
                );
                return Err(Failed);
            }
        };

        let view = match block::parse_block(&buf) {
            Ok(view) => view,
            Err(e) => {
                error_flushing(&mut out, format!("corrupted tree block at {bytenr}: {e}"));
                return Err(Failed);
            }
        };

        if let Err(e) = print_tree(&mut out, &fs, &view) {
            error_flushing(
                &mut out,
                format!("failed to print tree block at {bytenr}: {e}"),
            );
            return Err(Failed);
        }
    }

    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use btrfs_rs::disk::consts::{block_group, csum_type, limits, magic, objectid, super_offset};
    use btrfs_rs::disk::{csum, Chunk, DiskKey, Header, Item, KeyPtr, KeyType, Stripe, SuperBlock};
    use btrfs_rs::sizes::*;
    use zerocopy::{FromZeros, IntoBytes};

    const CHUNK_ROOT: u64 = 0x110000;
    const SYSTEM_START: u64 = 0x100000;
    const NODESIZE: usize = SZ_16K;
    const HEADER_SIZE: usize = size_of::<Header>();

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

    fn chunk_tree_leaf() -> Vec<u8> {
        let mut header = Header::new_zeroed();
        header.bytenr = CHUNK_ROOT.into();
        header.level = 0;
        header.nritems = 1.into();
        header.owner = objectid::CHUNK_TREE.into();
        header.generation = 5.into();
        header.fsid = [0x11; 16];

        let chunks = [(SYSTEM_START, chunk_item(block_group::SYSTEM, SYSTEM_START))];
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

    fn node_block(bytenr: u64, child_bytenr: u64) -> Vec<u8> {
        let mut header = Header::new_zeroed();
        header.bytenr = bytenr.into();
        header.level = 1;
        header.nritems = 1.into();
        header.owner = objectid::FS_TREE.into();
        header.generation = 6.into();
        header.fsid = [0x11; 16];

        let mut ptr = KeyPtr::new_zeroed();
        ptr.key.objectid = 256.into();
        ptr.key.r#type = KeyType::INODE_ITEM.0;
        ptr.key.offset = 0.into();
        ptr.blockptr = child_bytenr.into();
        ptr.generation = 6.into();

        let mut buf = vec![0u8; NODESIZE];
        buf[..HEADER_SIZE].copy_from_slice(header.as_bytes());
        buf[HEADER_SIZE..HEADER_SIZE + size_of::<KeyPtr>()].copy_from_slice(ptr.as_bytes());

        let csum = csum::compute(csum_type::CRC32, &buf[limits::CSUM_SIZE..]).unwrap();
        buf[..limits::CSUM_SIZE].copy_from_slice(&csum);
        buf
    }

    fn device_image_with_node(node_bytenr: u64) -> Vec<u8> {
        let mut sb = SuperBlock::new_zeroed();
        sb.bytenr = super_offset(0).into();
        sb.magic = magic::BTRFS.into();
        sb.csum_type = csum_type::CRC32.into();
        sb.fsid = [0x11; 16];
        sb.dev_item.fsid = [0x11; 16];
        sb.nodesize = (SZ_16K as u32).into();
        sb.sectorsize = (SZ_4K as u32).into();
        sb.stripesize = (SZ_4K as u32).into();
        sb.total_bytes = (SZ_64M as u64).into();
        sb.bytes_used = (SZ_1M as u64).into();
        sb.num_devices = 1.into();
        sb.chunk_root = CHUNK_ROOT.into();
        sb.chunk_root_generation = 5.into();
        sb.root = node_bytenr.into();
        sb.generation = 6.into();
        sb.dev_item.devid = 1.into();

        let array = [
            chunk_key(SYSTEM_START).as_bytes(),
            &chunk_item(block_group::SYSTEM, SYSTEM_START),
        ]
        .concat();
        sb.sys_chunk_array_size = (array.len() as u32).into();
        sb.sys_chunk_array[..array.len()].copy_from_slice(&array);

        let csum = csum::compute(csum_type::CRC32, &sb.as_bytes()[limits::CSUM_SIZE..]).unwrap();
        sb.csum = csum;

        let mut image = vec![0u8; 3 * SZ_1M];
        image[super_offset(0) as usize..][..SZ_4K].copy_from_slice(sb.as_bytes());
        image[CHUNK_ROOT as usize..][..NODESIZE].copy_from_slice(&chunk_tree_leaf());
        image[node_bytenr as usize..][..NODESIZE]
            .copy_from_slice(&node_block(node_bytenr, CHUNK_ROOT));
        image
    }

    struct TestDevice(PathBuf);

    impl TestDevice {
        fn new(name: &str, image: &[u8]) -> TestDevice {
            let path = std::env::temp_dir()
                .join(format!("btrfs-dump-tree-{}-{name}.img", std::process::id()));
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
    fn dump_tree_without_block_option_is_rejected() {
        let dev = TestDevice::new("noblock", &device_image_with_node(0x120000));
        let args = Args {
            block: Vec::new(),
            device: dev.0.clone(),
        };
        assert!(run(args).is_err());
    }

    #[test]
    fn dump_tree_node_succeeds() {
        let node_bytenr = 0x120000;
        let dev = TestDevice::new("node", &device_image_with_node(node_bytenr));
        let args = Args {
            block: vec![node_bytenr],
            device: dev.0.clone(),
        };
        assert!(run(args).is_ok());
    }

    #[test]
    fn dump_tree_multiple_blocks_succeeds() {
        let node_bytenr = 0x120000;
        let dev = TestDevice::new("multiple", &device_image_with_node(node_bytenr));
        let args = Args {
            block: vec![node_bytenr, node_bytenr],
            device: dev.0.clone(),
        };
        assert!(run(args).is_ok());
    }

    #[test]
    fn dump_tree_leaf_succeeds() {
        let dev = TestDevice::new("leaf", &device_image_with_node(0x120000));
        // CHUNK_ROOT is a leaf (level 0) containing CHUNK_ITEM
        let args = Args {
            block: vec![CHUNK_ROOT],
            device: dev.0.clone(),
        };
        assert!(run(args).is_ok());
    }
}
