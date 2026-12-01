//! `btrfs-rs inspect-internal dump-tree`, see `cmds/inspect-dump-tree.c`.

use std::io::{self, BufWriter, Write};
use std::path::PathBuf;

use btrfs_rs::disk::block;
use btrfs_rs::disk::consts::objectid;
use btrfs_rs::disk::{DiskKey, Key, KeyType, RootItem};
use btrfs_rs::fs::find_root;
use btrfs_rs::fs::search::{next_item, path_item, search_slot};
use btrfs_rs::fs::tree_block::{read_tree_block, Check};
use btrfs_rs::fs::Fs;
use clap::Args as ClapArgs;

use super::{Failed, Result};
use crate::messages::error_flushing;
use crate::print_tree::{dump_tree_bfs, print_key, print_tree};
use zerocopy::FromBytes;

#[derive(ClapArgs)]
#[command(override_usage = "btrfs-rs inspect-internal dump-tree [options] <device>")]
pub struct Args {
    /// specify block bytenr to dump (can be specified multiple times)
    #[arg(short = 'b', long = "block", action = clap::ArgAction::Append)]
    pub block: Vec<u64>,

    /// dump only trees with the given ID or name (can be specified multiple times)
    #[arg(
        short = 't',
        long = "tree",
        value_name = "TREE_ID",
        action = clap::ArgAction::Append,
        value_parser = parse_tree_id,
        conflicts_with = "block",
    )]
    pub tree: Vec<u64>,

    /// device to read
    pub device: PathBuf,
}

fn parse_tree_id(s: &str) -> std::result::Result<u64, String> {
    if let Ok(id) = s.parse::<u64>() {
        return Ok(id);
    }
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        if let Ok(id) = u64::from_str_radix(hex, 16) {
            return Ok(id);
        }
    }

    let mut clean = s.trim().to_uppercase();
    if let Some(rest) = clean.strip_prefix("BTRFS_") {
        clean = rest.to_string();
    }
    if let Some(rest) = clean.strip_suffix("_OBJECTID") {
        clean = rest.to_string();
    }
    if let Some(rest) = clean.strip_suffix("_TREE") {
        clean = rest.to_string();
    }

    match clean.as_str() {
        "ROOT" => Ok(objectid::ROOT_TREE),
        "EXTENT" => Ok(objectid::EXTENT_TREE),
        "CHUNK" => Ok(objectid::CHUNK_TREE),
        "DEV" | "DEVICE" => Ok(objectid::DEV_TREE),
        "FS" => Ok(objectid::FS_TREE),
        "ROOT_TREE_DIR" | "DIRECTORY" => Ok(objectid::ROOT_TREE_DIR),
        "CSUM" | "CHECKSUM" => Ok(objectid::CSUM_TREE),
        "ORPHAN" => Ok(objectid::ORPHAN),
        "TREE_LOG" | "TREE-LOG" | "LOG" => Ok(objectid::TREE_LOG),
        "TREE_LOG_FIXUP" | "TREE-LOG-FIXUP" | "LOG_FIXUP" | "LOG-FIXUP" => {
            Ok(objectid::TREE_LOG_FIXUP)
        }
        "TREE_RELOC" | "TREE-RELOC" | "RELOC" => Ok(objectid::TREE_RELOC),
        "DATA_RELOC" | "DATA-RELOC" => Ok(objectid::DATA_RELOC_TREE),
        "EXTENT_CSUM" => Ok(objectid::EXTENT_CSUM),
        "QUOTA" => Ok(objectid::QUOTA_TREE),
        "UUID" => Ok(objectid::UUID_TREE),
        "FREE_SPACE" | "FREE-SPACE" => Ok(objectid::FREE_SPACE_TREE),
        "BLOCK_GROUP" | "BLOCK-GROUP" => Ok(objectid::BLOCK_GROUP_TREE),
        "RAID_STRIPE" | "RAID-STRIPE" => Ok(objectid::RAID_STRIPE_TREE),
        _ => Err(format!("cannot parse tree id: {s}")),
    }
}

fn tree_prefix(objectid: u64) -> &'static str {
    match objectid {
        objectid::ROOT_TREE => "root",
        objectid::EXTENT_TREE => "extent",
        objectid::CHUNK_TREE => "chunk",
        objectid::DEV_TREE => "device",
        objectid::FS_TREE => "fs",
        objectid::ROOT_TREE_DIR => "directory",
        objectid::CSUM_TREE => "checksum",
        objectid::ORPHAN => "orphan",
        objectid::TREE_LOG => "log",
        objectid::TREE_LOG_FIXUP => "log fixup",
        objectid::TREE_RELOC => "reloc",
        objectid::DATA_RELOC_TREE => "data reloc",
        objectid::EXTENT_CSUM => "extent checksum",
        objectid::QUOTA_TREE => "quota",
        objectid::UUID_TREE => "uuid",
        objectid::FREE_SPACE_TREE => "free space",
        objectid::MULTIPLE => "multiple",
        objectid::BLOCK_GROUP_TREE => "block group",
        objectid::RAID_STRIPE_TREE => "raid stripe",
        _ => "file",
    }
}

fn dump_full_tree(out: &mut impl Write, fs: &Fs) -> Result {
    // 1. Root tree
    writeln!(out, "root tree")?;
    dump_tree_bfs(
        out,
        fs,
        fs.tree_root.bytenr,
        &Check {
            level: Some(fs.tree_root.level),
            generation: Some(fs.tree_root.generation),
        },
    )?;

    // 2. Chunk tree
    writeln!(out, "chunk tree")?;
    dump_tree_bfs(
        out,
        fs,
        fs.chunk_root.bytenr,
        &Check {
            level: Some(fs.chunk_root.level),
            generation: Some(fs.chunk_root.generation),
        },
    )?;

    // 3. Log root tree (if present in superblock)
    let log_root = fs.superblock.log_root.get();
    if log_root != 0 {
        writeln!(out, "log root tree")?;
        dump_tree_bfs(
            out,
            fs,
            log_root,
            &Check {
                level: Some(fs.superblock.log_root_level),
                generation: None,
            },
        )?;
    }

    // 4. All trees in the tree of tree roots
    let key = Key {
        objectid: 0,
        r#type: KeyType::ROOT_ITEM,
        offset: 0,
    };
    let (mut path, _) = match search_slot(fs, &fs.tree_root, &key) {
        Ok(res) => res,
        Err(e) => {
            error_flushing(out, format!("cannot read ROOT_ITEM from root tree: {e}"));
            return Err(Failed);
        }
    };

    loop {
        let item_opt = match path_item(&path) {
            Ok(item) => item,
            Err(e) => {
                error_flushing(out, format!("failed to read item from root tree: {e}"));
                return Err(Failed);
            }
        };

        if let Some((found_key, data)) = item_opt {
            if found_key.r#type == KeyType::ROOT_ITEM {
                let Ok((ri, _)) = RootItem::ref_from_prefix(data) else {
                    error_flushing(
                        out,
                        format!(
                            "bad root item size for key ({} {} {})",
                            found_key.objectid, found_key.r#type.0, found_key.offset
                        ),
                    );
                    let advanced = match next_item(fs, &mut path) {
                        Ok(b) => b,
                        Err(e) => {
                            error_flushing(out, format!("failed to advance item: {e}"));
                            return Err(Failed);
                        }
                    };
                    if !advanced {
                        break;
                    }
                    continue;
                };

                let prefix = tree_prefix(found_key.objectid);
                write!(out, "{prefix} tree key ")?;
                print_key(out, &DiskKey::from(&found_key))?;
                writeln!(out, " ")?;

                dump_tree_bfs(
                    out,
                    fs,
                    ri.bytenr.get(),
                    &Check {
                        level: Some(ri.level),
                        generation: Some(ri.generation.get()),
                    },
                )?;
            }
        }

        match next_item(fs, &mut path) {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) => {
                error_flushing(out, format!("failed to advance item in root tree: {e}"));
                return Err(Failed);
            }
        }
    }

    Ok(())
}

fn dump_single_tree(out: &mut impl Write, fs: &Fs, tree_id: u64) -> Result {
    if tree_id == objectid::ROOT_TREE {
        writeln!(out, "root tree")?;
        dump_tree_bfs(
            out,
            fs,
            fs.tree_root.bytenr,
            &Check {
                level: Some(fs.tree_root.level),
                generation: Some(fs.tree_root.generation),
            },
        )?;
        return Ok(());
    }

    if tree_id == objectid::CHUNK_TREE {
        writeln!(out, "chunk tree")?;
        dump_tree_bfs(
            out,
            fs,
            fs.chunk_root.bytenr,
            &Check {
                level: Some(fs.chunk_root.level),
                generation: Some(fs.chunk_root.generation),
            },
        )?;
        return Ok(());
    }

    if tree_id == objectid::TREE_LOG {
        let log_root = fs.superblock.log_root.get();
        if log_root == 0 {
            error_flushing(out, "cannot print log root tree, no log tree");
            return Err(Failed);
        }
        writeln!(out, "log root tree")?;
        dump_tree_bfs(
            out,
            fs,
            log_root,
            &Check {
                level: Some(fs.superblock.log_root_level),
                generation: None,
            },
        )?;
        return Ok(());
    }

    let root = match find_root(fs, tree_id) {
        Ok(Some(root)) => root,
        Ok(None) => {
            error_flushing(out, format!("cannot find root for tree {tree_id}"));
            return Err(Failed);
        }
        Err(e) => {
            error_flushing(
                out,
                format!("failed to read root item for tree {tree_id}: {e}"),
            );
            return Err(Failed);
        }
    };

    let prefix = tree_prefix(tree_id);
    let disk_key = DiskKey::from(&root.key);
    write!(out, "{prefix} tree key ")?;
    print_key(out, &disk_key)?;
    writeln!(out, " ")?;

    dump_tree_bfs(
        out,
        fs,
        root.bytenr,
        &Check {
            level: Some(root.level),
            generation: Some(root.generation),
        },
    )?;

    Ok(())
}

pub fn run(args: Args) -> Result {
    let mut out = BufWriter::new(io::stdout().lock());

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

    if !args.block.is_empty() {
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
    } else if !args.tree.is_empty() {
        for tree_id in args.tree {
            dump_single_tree(&mut out, &fs, tree_id)?;
        }
    } else {
        dump_full_tree(&mut out, &fs)?;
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
        ptr.generation = 5.into();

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
        sb.root_level = 1;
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
    fn dump_tree_default_full_dump_succeeds() {
        let dev = TestDevice::new("fulldump", &device_image_with_node(0x120000));
        let args = Args {
            block: Vec::new(),
            tree: Vec::new(),
            device: dev.0.clone(),
        };
        assert!(run(args).is_ok());
    }

    #[test]
    fn dump_tree_node_succeeds() {
        let node_bytenr = 0x120000;
        let dev = TestDevice::new("node", &device_image_with_node(node_bytenr));
        let args = Args {
            block: vec![node_bytenr],
            tree: Vec::new(),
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
            tree: Vec::new(),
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
            tree: Vec::new(),
            device: dev.0.clone(),
        };
        assert!(run(args).is_ok());
    }

    #[test]
    fn dump_tree_single_tree_option_succeeds() {
        let dev = TestDevice::new("singletree", &device_image_with_node(0x120000));
        let args = Args {
            block: Vec::new(),
            tree: vec![objectid::CHUNK_TREE],
            device: dev.0.clone(),
        };
        assert!(run(args).is_ok());
    }

    #[test]
    fn dump_tree_duplicated_tree_option_succeeds() {
        let dev = TestDevice::new("duptree", &device_image_with_node(0x120000));
        let args = Args {
            block: Vec::new(),
            tree: vec![objectid::CHUNK_TREE, objectid::CHUNK_TREE],
            device: dev.0.clone(),
        };
        assert!(run(args).is_ok());
    }

    #[test]
    fn parse_tree_id_names() {
        assert_eq!(parse_tree_id("root").unwrap(), objectid::ROOT_TREE);
        assert_eq!(parse_tree_id("ROOT_TREE").unwrap(), objectid::ROOT_TREE);
        assert_eq!(
            parse_tree_id("BTRFS_ROOT_TREE_OBJECTID").unwrap(),
            objectid::ROOT_TREE
        );
        assert_eq!(parse_tree_id("chunk").unwrap(), objectid::CHUNK_TREE);
        assert_eq!(parse_tree_id("extent").unwrap(), objectid::EXTENT_TREE);
        assert_eq!(parse_tree_id("device").unwrap(), objectid::DEV_TREE);
        assert_eq!(parse_tree_id("fs").unwrap(), objectid::FS_TREE);
        assert_eq!(parse_tree_id("csum").unwrap(), objectid::CSUM_TREE);
        assert_eq!(parse_tree_id("checksum").unwrap(), objectid::CSUM_TREE);
        assert_eq!(parse_tree_id("5").unwrap(), 5);
        assert_eq!(parse_tree_id("0x100").unwrap(), 256);
        assert!(parse_tree_id("invalid_name").is_err());
    }
}
