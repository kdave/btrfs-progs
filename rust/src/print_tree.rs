//! Text output of on-disk structures that several commands print, see
//! `kernel-shared/print-tree.c`.

use std::collections::VecDeque;
use std::io::{self, Write};

use chrono::{DateTime, Local};

use btrfs_rs::disk::block::{self, item_data, View};
use btrfs_rs::disk::consts::{
    backref_rev, block_group, compat_ro, compress_type, extent_flag, file_extent_type, file_type,
    header_flag, incompat, inode_flag, limits, magic, objectid, root_flag, super_flag,
};
use btrfs_rs::disk::{
    csum, BlockGroupItem, Chunk, DevExtent, DevItem, DirItem, DirLogItem, DiskKey, ExtentDataRef,
    ExtentInlineRef, ExtentItem, ExtentOwnerRef, FileExtentItem, FreeSpaceHeader, FreeSpaceInfo,
    Header, InodeExtref, InodeItem, InodeRef, KeyPtr, KeyType, Le64, QgroupInfoItem,
    QgroupLimitItem, QgroupStatusItem, RaidStride, RootBackup, RootItem, RootRef, SharedDataRef,
    Stripe, SuperBlock, Timespec, TreeBlockInfo, LEGACY_ROOT_ITEM_SIZE,
};
use btrfs_rs::fs::tree_block::{read_tree_block, Check};
use btrfs_rs::fs::Fs;
use zerocopy::{FromBytes, FromZeros, IntoBytes};

use crate::messages::error_flushing;
use crate::util::uuid_unparse;

fn qgroup_subvolid(qgroupid: u64) -> u64 {
    qgroupid & ((1 << btrfs_rs::disk::consts::qgroup::LEVEL_SHIFT) - 1)
}

fn key_type_name(key_type: KeyType) -> Option<&'static str> {
    Some(match key_type {
        KeyType::INODE_ITEM => "INODE_ITEM",
        KeyType::INODE_REF => "INODE_REF",
        KeyType::INODE_EXTREF => "INODE_EXTREF",
        KeyType::DIR_ITEM => "DIR_ITEM",
        KeyType::DIR_INDEX => "DIR_INDEX",
        KeyType::DIR_LOG_ITEM => "DIR_LOG_ITEM",
        KeyType::DIR_LOG_INDEX => "DIR_LOG_INDEX",
        KeyType::XATTR_ITEM => "XATTR_ITEM",
        KeyType::FSCRYPT_INODE_CTX => "FSCRYPT_INODE_CTX",
        KeyType::FSCRYPT_CTX => "FSCRYPT_CTX",
        KeyType::VERITY_DESC_ITEM => "VERITY_DESC_ITEM",
        KeyType::VERITY_MERKLE_ITEM => "VERITY_MERKLE_ITEM",
        KeyType::ORPHAN_ITEM => "ORPHAN_ITEM",
        KeyType::ROOT_ITEM => "ROOT_ITEM",
        KeyType::ROOT_REF => "ROOT_REF",
        KeyType::ROOT_BACKREF => "ROOT_BACKREF",
        KeyType::EXTENT_ITEM => "EXTENT_ITEM",
        KeyType::METADATA_ITEM => "METADATA_ITEM",
        KeyType::TREE_BLOCK_REF => "TREE_BLOCK_REF",
        KeyType::SHARED_BLOCK_REF => "SHARED_BLOCK_REF",
        KeyType::EXTENT_DATA_REF => "EXTENT_DATA_REF",
        KeyType::SHARED_DATA_REF => "SHARED_DATA_REF",
        KeyType::EXTENT_REF_V0 => "EXTENT_REF_V0",
        KeyType::EXTENT_OWNER_REF => "EXTENT_OWNER_REF",
        KeyType::CSUM_ITEM => "CSUM_ITEM",
        KeyType::EXTENT_CSUM => "EXTENT_CSUM",
        KeyType::EXTENT_DATA => "EXTENT_DATA",
        KeyType::BLOCK_GROUP_ITEM => "BLOCK_GROUP_ITEM",
        KeyType::FREE_SPACE_INFO => "FREE_SPACE_INFO",
        KeyType::FREE_SPACE_EXTENT => "FREE_SPACE_EXTENT",
        KeyType::FREE_SPACE_BITMAP => "FREE_SPACE_BITMAP",
        KeyType::CHUNK_ITEM => "CHUNK_ITEM",
        KeyType::DEV_ITEM => "DEV_ITEM",
        KeyType::DEV_EXTENT => "DEV_EXTENT",
        KeyType::TEMPORARY_ITEM => "TEMPORARY_ITEM",
        KeyType::DEV_REPLACE => "DEV_REPLACE",
        KeyType::STRING_ITEM => "STRING_ITEM",
        KeyType::QGROUP_STATUS => "QGROUP_STATUS",
        KeyType::QGROUP_RELATION => "QGROUP_RELATION",
        KeyType::QGROUP_INFO => "QGROUP_INFO",
        KeyType::QGROUP_LIMIT => "QGROUP_LIMIT",
        KeyType::PERSISTENT_ITEM => "PERSISTENT_ITEM",
        KeyType::UUID_KEY_SUBVOL => "UUID_KEY_SUBVOL",
        KeyType::UUID_KEY_RECEIVED_SUBVOL => "UUID_KEY_RECEIVED_SUBVOL",
        KeyType::RAID_STRIPE => "RAID_STRIPE",
        KeyType::IDENTITY_REMAP => "IDENTITY_REMAP",
        KeyType::REMAP => "REMAP",
        KeyType::REMAP_BACKREF => "REMAP_BACKREF",
        _ => return None,
    })
}

fn key_type_string(objectid: u64, key_type: KeyType) -> String {
    if key_type.0 == 0 && objectid == btrfs_rs::disk::consts::objectid::FREE_SPACE {
        return "UNTYPED".to_string();
    }
    match key_type_name(key_type) {
        Some(name) => name.to_string(),
        None => format!("UNKNOWN.{}", key_type.0),
    }
}

fn objectid_string(id: u64, key_type: KeyType) -> String {
    match key_type {
        KeyType::PERSISTENT_ITEM => {
            return if id == objectid::DEV_STATS {
                "DEV_STATS".to_string()
            } else {
                id.to_string()
            };
        }
        KeyType::DEV_EXTENT => return id.to_string(),
        KeyType::QGROUP_RELATION => {
            return format!(
                "{}/{}",
                btrfs_rs::disk::qgroup_level(id),
                qgroup_subvolid(id)
            );
        }
        KeyType::UUID_KEY_SUBVOL | KeyType::UUID_KEY_RECEIVED_SUBVOL => {
            return format!("0x{id:016x}");
        }
        _ => {}
    }

    let name = match id {
        // Same value as DEV_ITEMS, told apart by the key type
        objectid::ROOT_TREE if key_type == KeyType::DEV_ITEM => "DEV_ITEMS",
        objectid::ROOT_TREE => "ROOT_TREE",
        objectid::EXTENT_TREE => "EXTENT_TREE",
        objectid::CHUNK_TREE => "CHUNK_TREE",
        objectid::DEV_TREE => "DEV_TREE",
        objectid::FS_TREE => "FS_TREE",
        objectid::ROOT_TREE_DIR => "ROOT_TREE_DIR",
        objectid::CSUM_TREE => "CSUM_TREE",
        objectid::BALANCE => "BALANCE",
        objectid::ORPHAN => "ORPHAN",
        objectid::TREE_LOG => "TREE_LOG",
        objectid::TREE_LOG_FIXUP => "LOG_FIXUP",
        objectid::TREE_RELOC => "TREE_RELOC",
        objectid::DATA_RELOC_TREE => "DATA_RELOC_TREE",
        objectid::EXTENT_CSUM => "EXTENT_CSUM",
        objectid::FREE_SPACE => "FREE_SPACE",
        objectid::FREE_INO => "FREE_INO",
        objectid::QUOTA_TREE => "QUOTA_TREE",
        objectid::UUID_TREE => "UUID_TREE",
        objectid::FREE_SPACE_TREE => "FREE_SPACE_TREE",
        objectid::MULTIPLE => "MULTIPLE",
        objectid::BLOCK_GROUP_TREE => "BLOCK_GROUP_TREE",
        objectid::CSUM_CHANGE => "CSUM_CHANGE",
        objectid::RAID_STRIPE_TREE => "RAID_STRIPE_TREE",
        objectid::REMAP_TREE => "REMAP_TREE",
        u64::MAX => "-1",
        objectid::FIRST_CHUNK_TREE if key_type == KeyType::CHUNK_ITEM => "FIRST_CHUNK_TREE",
        _ => return id.to_string(),
    };
    name.to_string()
}

/// `btrfs_print_key()`
pub fn print_key(out: &mut impl Write, key: &DiskKey) -> io::Result<()> {
    let id = key.objectid.get();
    let key_type = KeyType(key.r#type);
    let offset = key.offset.get();

    write!(
        out,
        "key ({} {}",
        objectid_string(id, key_type),
        key_type_string(id, key_type)
    )?;
    match key_type {
        KeyType::QGROUP_RELATION | KeyType::QGROUP_INFO | KeyType::QGROUP_LIMIT => write!(
            out,
            " {}/{})",
            btrfs_rs::disk::qgroup_level(offset),
            qgroup_subvolid(offset)
        ),
        KeyType::UUID_KEY_SUBVOL | KeyType::UUID_KEY_RECEIVED_SUBVOL => {
            write!(out, " 0x{offset:016x})")
        }
        // The offset is the tree id, which can be negative for a reloc tree
        KeyType::ROOT_ITEM if id == objectid::TREE_RELOC => {
            write!(out, " {})", objectid_string(offset, key_type))
        }
        KeyType::ROOT_ITEM => write!(out, " {offset})"),
        _ if offset == u64::MAX => write!(out, " -1)"),
        _ => write!(out, " {offset})"),
    }
}

fn header_flags_to_str(flags: u64) -> String {
    let mut parts = Vec::new();
    if flags & header_flag::WRITTEN != 0 {
        parts.push("WRITTEN");
    }
    if flags & header_flag::RELOC != 0 {
        parts.push("RELOC");
    }
    parts.join("|")
}

pub fn print_header_info(out: &mut impl Write, header: &Header, free_space: u32) -> io::Result<()> {
    let flags = header.flags.get() & !backref_rev::MASK;
    let backref_rev = header.flags.get() >> backref_rev::SHIFT;
    let flags_str = header_flags_to_str(flags);
    let owner = objectid_string(header.owner.get(), KeyType(0));

    if header.level > 0 {
        writeln!(
            out,
            "node {} level {} items {} free space {} generation {} owner {owner}",
            header.bytenr.get(),
            header.level,
            header.nritems.get(),
            free_space,
            header.generation.get(),
        )?;
        writeln!(
            out,
            "node {} flags 0x{:x}({flags_str}) backref revision {backref_rev}",
            header.bytenr.get(),
            flags
        )?;
    } else {
        writeln!(
            out,
            "leaf {} items {} free space {} generation {} owner {owner}",
            header.bytenr.get(),
            header.nritems.get(),
            free_space,
            header.generation.get(),
        )?;
        writeln!(
            out,
            "leaf {} flags 0x{:x}({flags_str}) backref revision {backref_rev}",
            header.bytenr.get(),
            flags
        )?;
    }
    writeln!(out, "fs uuid {}", uuid_unparse(&header.fsid))?;
    writeln!(out, "chunk uuid {}", uuid_unparse(&header.chunk_tree_uuid))?;
    Ok(())
}

/// `btrfs_print_tree()` / `btrfs_print_node()` for a node.
pub fn print_node(out: &mut impl Write, fs: &Fs, view: &View<'_>) -> io::Result<()> {
    let View::Node { header, ptrs } = view else {
        panic!("print_node called on a leaf");
    };

    let max_ptrs = (fs.nodesize as usize - size_of::<Header>()) / size_of::<KeyPtr>();
    let free_space = max_ptrs.saturating_sub(ptrs.len()) as u32;

    print_header_info(out, header, free_space)?;

    for ptr in *ptrs {
        write!(out, "\t")?;
        print_key(out, &ptr.key)?;
        writeln!(
            out,
            " block {} gen {}",
            ptr.blockptr.get(),
            ptr.generation.get()
        )?;
    }
    Ok(())
}

/// `print_dev_item()`, `data` is the item payload.
pub fn print_dev_item(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let Ok((dev, _)) = DevItem::ref_from_prefix(data) else {
        return writeln!(out, "\t\tdev item invalid");
    };
    writeln!(
        out,
        "\t\tdevid {} total_bytes {} bytes_used {}",
        dev.devid.get(),
        dev.total_bytes.get(),
        dev.bytes_used.get()
    )?;
    writeln!(
        out,
        "\t\tio_align {} io_width {} sector_size {} type {}",
        dev.io_align.get(),
        dev.io_width.get(),
        dev.sector_size.get(),
        dev.r#type.get()
    )?;
    writeln!(
        out,
        "\t\tgeneration {} start_offset {} dev_group {}",
        dev.generation.get(),
        dev.start_offset.get(),
        dev.dev_group.get()
    )?;
    writeln!(
        out,
        "\t\tseek_speed {} bandwidth {}",
        dev.seek_speed, dev.bandwidth
    )?;
    writeln!(out, "\t\tuuid {}", uuid_unparse(&dev.uuid))?;
    writeln!(out, "\t\tfsid {}", uuid_unparse(&dev.fsid))
}

fn print_escaped_name(out: &mut impl Write, name: &[u8]) -> io::Result<()> {
    for &b in name {
        if (0x20..0x7f).contains(&b) && b != b'\\' {
            write!(out, "{}", b as char)?;
        } else {
            write!(out, "\\x{b:02x}")?;
        }
    }
    Ok(())
}

fn print_timespec(out: &mut impl Write, prefix: &str, timespec: &Timespec) -> io::Result<()> {
    let sec = timespec.sec.get() as i64;
    let nsec = timespec.nsec.get();
    match DateTime::from_timestamp(sec, nsec) {
        Some(dt) => {
            let local_dt: DateTime<Local> = DateTime::from(dt);
            writeln!(
                out,
                "{prefix}{sec}.{nsec} ({})",
                local_dt.format("%Y-%m-%d %H:%M:%S")
            )
        }
        None => writeln!(out, "{prefix}{sec}.{nsec}"),
    }
}

fn inode_flags_to_str(flags: u64) -> String {
    if flags == 0 {
        return "none".to_string();
    }
    let names = [
        (inode_flag::NODATASUM, "NODATASUM"),
        (inode_flag::NODATACOW, "NODATACOW"),
        (inode_flag::READONLY, "READONLY"),
        (inode_flag::NOCOMPRESS, "NOCOMPRESS"),
        (inode_flag::PREALLOC, "PREALLOC"),
        (inode_flag::SYNC, "SYNC"),
        (inode_flag::IMMUTABLE, "IMMUTABLE"),
        (inode_flag::APPEND, "APPEND"),
        (inode_flag::NODUMP, "NODUMP"),
        (inode_flag::NOATIME, "NOATIME"),
        (inode_flag::DIRSYNC, "DIRSYNC"),
        (inode_flag::COMPRESS, "COMPRESS"),
        (inode_flag::ENCRYPT, "ENCRYPT"),
    ];
    let mut parts = Vec::new();
    for (bit, name) in names {
        if flags & bit != 0 {
            parts.push(name);
        }
    }
    if parts.is_empty() {
        format!("unknown flag: 0x{flags:x}")
    } else {
        parts.join("|")
    }
}

/// `print_inode_item()`
pub fn print_inode_item(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let Ok((item, _)) = InodeItem::ref_from_prefix(data) else {
        return writeln!(out, "\t\tinode item invalid");
    };
    let flags = item.flags.get();
    let flags_str = inode_flags_to_str(flags);
    writeln!(
        out,
        "\t\tgeneration {} transid {} size {} nbytes {}",
        item.generation.get(),
        item.transid.get(),
        item.size.get(),
        item.nbytes.get()
    )?;
    writeln!(
        out,
        "\t\tblock group {} mode {:o} links {} uid {} gid {} rdev {}",
        item.block_group.get(),
        item.mode.get(),
        item.nlink.get(),
        item.uid.get(),
        item.gid.get(),
        item.rdev.get()
    )?;
    writeln!(
        out,
        "\t\tsequence {} flags 0x{:x}({flags_str})",
        item.sequence.get(),
        flags
    )?;
    print_timespec(out, "\t\tatime ", &item.atime)?;
    print_timespec(out, "\t\tctime ", &item.ctime)?;
    print_timespec(out, "\t\tmtime ", &item.mtime)?;
    print_timespec(out, "\t\totime ", &item.otime)
}

/// `print_inode_ref_item()`
pub fn print_inode_ref_item(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let mut offset = 0;
    while offset < data.len() {
        let Ok((ref_item, rest)) = InodeRef::ref_from_prefix(&data[offset..]) else {
            break;
        };
        let name_len = ref_item.name_len.get() as usize;
        let name = rest.get(..name_len).unwrap_or(&[]);
        write!(
            out,
            "\t\tindex {} namelen {name_len} name: ",
            ref_item.index.get()
        )?;
        print_escaped_name(out, name)?;
        writeln!(out)?;
        offset += size_of::<InodeRef>() + name_len;
    }
    Ok(())
}

/// `print_inode_extref_item()`
pub fn print_inode_extref_item(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let mut offset = 0;
    while offset < data.len() {
        let Ok((extref, rest)) = InodeExtref::ref_from_prefix(&data[offset..]) else {
            break;
        };
        let name_len = extref.name_len.get() as usize;
        let name = rest.get(..name_len).unwrap_or(&[]);
        write!(
            out,
            "\t\tindex {} parent {} namelen {name_len} name: ",
            extref.index.get(),
            extref.parent_objectid.get()
        )?;
        print_escaped_name(out, name)?;
        writeln!(out)?;
        offset += size_of::<InodeExtref>() + name_len;
    }
    Ok(())
}

fn dir_item_type_str(ftype: u8) -> &'static str {
    match ftype {
        file_type::REG_FILE => "FILE",
        file_type::DIR => "DIR",
        file_type::CHRDEV => "CHRDEV",
        file_type::BLKDEV => "BLKDEV",
        file_type::FIFO => "FIFO",
        file_type::SOCK => "SOCK",
        file_type::SYMLINK => "SYMLINK",
        file_type::XATTR => "XATTR",
        _ => "UNKNOWN",
    }
}

/// `print_dir_item()`
pub fn print_dir_item(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let mut offset = 0;
    while offset < data.len() {
        let Ok((di, rest)) = DirItem::ref_from_prefix(&data[offset..]) else {
            break;
        };
        let name_len = di.name_len.get() as usize;
        let data_len = di.data_len.get() as usize;
        let total_item = size_of::<DirItem>() + name_len + data_len;
        if offset + total_item > data.len() {
            break;
        }

        write!(out, "\t\tlocation ")?;
        print_key(out, &di.location)?;
        writeln!(out, " type {}", dir_item_type_str(di.r#type))?;

        writeln!(
            out,
            "\t\ttransid {} data_len {data_len} name_len {name_len}",
            di.transid.get()
        )?;

        let name = rest.get(..name_len).unwrap_or(&[]);
        write!(out, "\t\tname: ")?;
        print_escaped_name(out, name)?;
        writeln!(out)?;

        if data_len > 0 {
            let item_data_slice = rest.get(name_len..name_len + data_len).unwrap_or(&[]);
            write!(out, "\t\tdata ")?;
            print_escaped_name(out, item_data_slice)?;
            writeln!(out)?;
        }

        offset += total_item;
    }
    Ok(())
}

fn compress_type_str(c: u8) -> &'static str {
    match c {
        compress_type::NONE => "none",
        compress_type::ZLIB => "zlib",
        compress_type::LZO => "lzo",
        compress_type::ZSTD => "zstd",
        _ => "unknown",
    }
}

/// `print_file_extent_item()`
pub fn print_file_extent_item(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let Ok((fi, _)) = FileExtentItem::ref_from_prefix(data) else {
        return writeln!(out, "\t\tfile extent invalid");
    };
    let gen = fi.generation.get();
    let extent_type = fi.r#type;
    let type_str = match extent_type {
        file_extent_type::INLINE => "inline",
        file_extent_type::REG => "regular",
        file_extent_type::PREALLOC => "prealloc",
        _ => "unknown",
    };
    writeln!(out, "\t\tgeneration {gen} type {extent_type} ({type_str})")?;

    let compress_str = compress_type_str(fi.compression);
    if extent_type == file_extent_type::INLINE {
        let inline_len = data.len().saturating_sub(21);
        writeln!(
            out,
            "\t\tinline extent data size {inline_len} ram_bytes {} compression {} ({compress_str}) encryption {}",
            fi.ram_bytes.get(),
            fi.compression,
            fi.encryption
        )
    } else if extent_type == file_extent_type::PREALLOC {
        writeln!(
            out,
            "\t\tprealloc data disk byte {} nr {}",
            fi.disk_bytenr.get(),
            fi.disk_num_bytes.get()
        )?;
        writeln!(
            out,
            "\t\tprealloc data offset {} nr {}",
            fi.offset.get(),
            fi.num_bytes.get()
        )
    } else {
        writeln!(
            out,
            "\t\textent data disk byte {} nr {}",
            fi.disk_bytenr.get(),
            fi.disk_num_bytes.get()
        )?;
        writeln!(
            out,
            "\t\textent data offset {} nr {} ram {}",
            fi.offset.get(),
            fi.num_bytes.get(),
            fi.ram_bytes.get()
        )?;
        writeln!(
            out,
            "\t\textent compression {} ({compress_str})",
            fi.compression
        )?;
        writeln!(out, "\t\textent encryption {}", fi.encryption)
    }
}

/// `print_dir_log_item()`
pub fn print_dir_log_item(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let Ok((dlog, _)) = DirLogItem::ref_from_prefix(data) else {
        return writeln!(out, "\t\tdir log item invalid");
    };
    writeln!(out, "\t\tdir log end {}", dlog.end.get())
}

fn root_flags_to_str(flags: u64) -> String {
    if flags & root_flag::SUBVOL_RDONLY != 0 {
        "RDONLY".to_string()
    } else {
        "none".to_string()
    }
}

/// `print_root_item()`
pub fn print_root_item(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    if data.len() < LEGACY_ROOT_ITEM_SIZE {
        return writeln!(out, "\t\tbad root item size, skipping");
    }

    let mut ri = RootItem::new_zeroed();
    let copy_len = data.len().min(size_of::<RootItem>());
    ri.as_mut_bytes()[..copy_len].copy_from_slice(&data[..copy_len]);

    let flags_str = root_flags_to_str(ri.flags.get());
    writeln!(
        out,
        "\t\tgeneration {} root_dirid {} bytenr {} byte_limit {} bytes_used {}",
        ri.generation.get(),
        ri.root_dirid.get(),
        ri.bytenr.get(),
        ri.byte_limit.get(),
        ri.bytes_used.get()
    )?;
    writeln!(
        out,
        "\t\tlast_snapshot {} flags 0x{:x}({flags_str}) refs {}",
        ri.last_snapshot.get(),
        ri.flags.get(),
        ri.refs.get()
    )?;
    write!(out, "\t\tdrop_progress ")?;
    print_key(out, &ri.drop_progress)?;
    writeln!(out, " drop_level {}", ri.drop_level)?;

    if data.len() < size_of::<RootItem>() {
        writeln!(out, "\t\tlevel {}", ri.level)?;
        return Ok(());
    }

    writeln!(
        out,
        "\t\tlevel {} generation_v2 {}",
        ri.level,
        ri.generation_v2.get()
    )?;

    if ri.generation.get() == ri.generation_v2.get() {
        writeln!(out, "\t\tuuid {}", uuid_unparse(&ri.uuid))?;
        writeln!(out, "\t\tparent_uuid {}", uuid_unparse(&ri.parent_uuid))?;
        writeln!(out, "\t\treceived_uuid {}", uuid_unparse(&ri.received_uuid))?;
        writeln!(
            out,
            "\t\tctransid {} otransid {} stransid {} rtransid {}",
            ri.ctransid.get(),
            ri.otransid.get(),
            ri.stransid.get(),
            ri.rtransid.get()
        )?;
        print_timespec(out, "\t\tctime ", &ri.ctime)?;
        print_timespec(out, "\t\totime ", &ri.otime)?;
        print_timespec(out, "\t\tstime ", &ri.stime)?;
        print_timespec(out, "\t\trtime ", &ri.rtime)?;
    }
    Ok(())
}

/// `print_root_ref()`
pub fn print_root_ref(out: &mut impl Write, data: &[u8], tag: &str) -> io::Result<()> {
    let Ok((ref_item, rest)) = RootRef::ref_from_prefix(data) else {
        return writeln!(out, "\t\troot {tag} invalid");
    };
    let name_len = ref_item.name_len.get() as usize;
    let name = rest.get(..name_len).unwrap_or(&[]);
    write!(
        out,
        "\t\troot {tag} key dirid {} sequence {} name ",
        ref_item.dirid.get(),
        ref_item.sequence.get()
    )?;
    print_escaped_name(out, name)?;
    writeln!(out)
}

/// `print_block_group_item()`
pub fn print_block_group_item(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let Ok((bgi, _)) = BlockGroupItem::ref_from_prefix(data) else {
        return writeln!(out, "\t\tblock group item invalid");
    };
    let flags_str = bg_flags_to_str(bgi.flags.get());
    writeln!(
        out,
        "\t\tblock group used {} chunk_objectid {} flags {flags_str}",
        bgi.used.get(),
        bgi.chunk_objectid.get()
    )
}

fn hash_extent_data_ref(root_objectid: u64, owner: u64, offset: u64) -> u64 {
    let high_crc = crc32c::crc32c(&root_objectid.to_le_bytes());
    let low_crc = crc32c::crc32c(&owner.to_le_bytes());
    let low_crc = crc32c::crc32c_append(low_crc, &offset.to_le_bytes());
    ((high_crc as u64) << 31) ^ (low_crc as u64)
}

fn extent_flags_to_str(flags: u64) -> String {
    let mut parts = Vec::new();
    if flags & extent_flag::DATA != 0 {
        parts.push("DATA");
    }
    if flags & extent_flag::TREE_BLOCK != 0 {
        parts.push("TREE_BLOCK");
    }
    if flags & extent_flag::FULL_BACKREF != 0 {
        parts.push("FULL_BACKREF");
    }
    parts.join("|")
}

/// `print_extent_item()` for `EXTENT_ITEM` and `METADATA_ITEM`.
pub fn print_extent_item(out: &mut impl Write, key: &DiskKey, data: &[u8]) -> io::Result<()> {
    let Ok((ei, rest)) = ExtentItem::ref_from_prefix(data) else {
        return writeln!(out, "\t\textent item invalid");
    };
    let flags = ei.flags.get();
    let flags_str = extent_flags_to_str(flags);
    writeln!(
        out,
        "\t\trefs {} gen {} flags {flags_str}",
        ei.refs.get(),
        ei.generation.get()
    )?;

    let is_metadata = KeyType(key.r#type) == KeyType::METADATA_ITEM;
    let mut offset = 0;
    if flags & extent_flag::TREE_BLOCK != 0 && !is_metadata {
        if let Ok((info, _)) = TreeBlockInfo::ref_from_prefix(rest) {
            write!(out, "\t\ttree block ")?;
            print_key(out, &info.key)?;
            writeln!(out, " level {}", info.level)?;
            offset += size_of::<TreeBlockInfo>();
        }
    } else if is_metadata {
        writeln!(out, "\t\ttree block skinny level {}", key.offset.get())?;
    }

    let inline_data = &rest[offset..];
    let mut cur = 0;
    while cur < inline_data.len() {
        let Ok((iref, inline_rest)) = ExtentInlineRef::ref_from_prefix(&inline_data[cur..]) else {
            break;
        };
        let iref_type = iref.r#type;
        let iref_offset = iref.offset.get();
        match KeyType(iref_type) {
            KeyType::TREE_BLOCK_REF => {
                let owner = objectid_string(iref_offset, KeyType(0));
                writeln!(
                    out,
                    "\t\t({iref_type} 0x{iref_offset:x}) tree block backref root {owner}"
                )?;
                cur += size_of::<ExtentInlineRef>();
            }
            KeyType::SHARED_BLOCK_REF => {
                writeln!(
                    out,
                    "\t\t({iref_type} 0x{iref_offset:x}) shared block backref parent {iref_offset}"
                )?;
                cur += size_of::<ExtentInlineRef>();
            }
            KeyType::EXTENT_DATA_REF => {
                let Ok((dref, _)) = ExtentDataRef::ref_from_prefix(&inline_data[cur + 1..]) else {
                    break;
                };
                let root = dref.root.get();
                let objid = dref.objectid.get();
                let off = dref.offset.get();
                let seq = hash_extent_data_ref(root, objid, off);
                let root_str = objectid_string(root, KeyType(0));
                writeln!(
                    out,
                    "\t\t({iref_type} 0x{seq:x}) extent data backref root {root_str} objectid {objid} offset {off} count {}",
                    dref.count.get()
                )?;
                cur += 1 + size_of::<ExtentDataRef>();
            }
            KeyType::SHARED_DATA_REF => {
                let Ok((sref, _)) = SharedDataRef::ref_from_prefix(inline_rest) else {
                    break;
                };
                writeln!(
                    out,
                    "\t\t({iref_type} 0x{iref_offset:x}) shared data backref parent {iref_offset} count {}",
                    sref.count.get()
                )?;
                cur += size_of::<ExtentInlineRef>() + size_of::<SharedDataRef>();
            }
            KeyType::EXTENT_OWNER_REF => {
                writeln!(
                    out,
                    "\t\t({iref_type} 0x{iref_offset:x}) extent owner root {iref_offset}"
                )?;
                cur += size_of::<ExtentInlineRef>();
            }
            _ => break,
        }
    }
    Ok(())
}

/// `print_extent_data_ref()`
pub fn print_extent_data_ref(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let Ok((dref, _)) = ExtentDataRef::ref_from_prefix(data) else {
        return writeln!(out, "\t\textent data ref invalid");
    };
    let root_str = objectid_string(dref.root.get(), KeyType(0));
    writeln!(
        out,
        "\t\textent data backref root {root_str} objectid {} offset {} count {}",
        dref.objectid.get(),
        dref.offset.get(),
        dref.count.get()
    )
}

/// `print_shared_data_ref()`
pub fn print_shared_data_ref(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let Ok((sref, _)) = SharedDataRef::ref_from_prefix(data) else {
        return writeln!(out, "\t\tshared data ref invalid");
    };
    writeln!(out, "\t\tshared data backref count {}", sref.count.get())
}

/// `print_extent_owner_ref()`
pub fn print_extent_owner_ref(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let Ok((oref, _)) = ExtentOwnerRef::ref_from_prefix(data) else {
        return writeln!(out, "\t\textent owner ref invalid");
    };
    writeln!(out, "\t\textent owner root {}", oref.root_id.get())
}

/// `print_csum_item()`
pub fn print_csum_item(out: &mut impl Write, fs: &Fs, offset: u64, data: &[u8]) -> io::Result<()> {
    let csum_size = if fs.csum_size == 0 { 4 } else { fs.csum_size };
    let length = (data.len() / csum_size) as u64 * fs.sectorsize as u64;
    writeln!(out, "\t\trange start {offset} length {length}")
}

/// `print_free_space_info()`
pub fn print_free_space_info(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let Ok((info, _)) = FreeSpaceInfo::ref_from_prefix(data) else {
        return writeln!(out, "\t\tfree space info invalid");
    };
    writeln!(
        out,
        "\t\tfree space info extent count {} flags {}",
        info.extent_count.get(),
        info.flags.get()
    )
}

/// `print_free_space_header()`
pub fn print_free_space_header(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let Ok((fsh, _)) = FreeSpaceHeader::ref_from_prefix(data) else {
        return writeln!(out, "\t\tfree space header invalid");
    };
    write!(out, "\t\tlocation ")?;
    print_key(out, &fsh.location)?;
    writeln!(out)?;
    writeln!(
        out,
        "\t\tcache generation {} entries {} bitmaps {}",
        fsh.generation.get(),
        fsh.num_entries.get(),
        fsh.num_bitmaps.get()
    )
}

/// `print_dev_extent()`
pub fn print_dev_extent(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let Ok((de, _)) = DevExtent::ref_from_prefix(data) else {
        return writeln!(out, "\t\tdev extent invalid");
    };
    writeln!(out, "\t\tdev extent chunk_tree {}", de.chunk_tree.get())?;
    writeln!(
        out,
        "\t\tchunk_objectid {} chunk_offset {} length {}",
        de.chunk_objectid.get(),
        de.chunk_offset.get(),
        de.length.get()
    )
}

/// `print_uuid_item()`
pub fn print_uuid_item(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    for chunk in data.as_chunks::<{ size_of::<Le64>() }>().0 {
        if let Ok((subvol_id, _)) = Le64::ref_from_prefix(chunk) {
            writeln!(out, "\t\tsubvol_id {}", subvol_id.get())?;
        }
    }
    Ok(())
}

/// `print_qgroup_status()`
pub fn print_qgroup_status(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let Ok((status, _)) = QgroupStatusItem::ref_from_prefix(data) else {
        return writeln!(out, "\t\tqgroup status invalid");
    };
    writeln!(
        out,
        "\t\tversion {} generation {} flags 0x{:x} rescan {}",
        status.version.get(),
        status.generation.get(),
        status.flags.get(),
        status.rescan.get()
    )
}

/// `print_qgroup_info()`
pub fn print_qgroup_info(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let Ok((info, _)) = QgroupInfoItem::ref_from_prefix(data) else {
        return writeln!(out, "\t\tqgroup info invalid");
    };
    writeln!(out, "\t\tgeneration {}", info.generation.get())?;
    writeln!(
        out,
        "\t\treferenced {} referenced compressed {}",
        info.rfer.get(),
        info.rfer_cmpr.get()
    )?;
    writeln!(
        out,
        "\t\texclusive {} exclusive compressed {}",
        info.excl.get(),
        info.excl_cmpr.get()
    )
}

/// `print_qgroup_limit()`
pub fn print_qgroup_limit(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let Ok((lim, _)) = QgroupLimitItem::ref_from_prefix(data) else {
        return writeln!(out, "\t\tqgroup limit invalid");
    };
    writeln!(out, "\t\tflags 0x{:x}", lim.flags.get())?;
    writeln!(
        out,
        "\t\tmax referenced {} max exclusive {}",
        lim.max_rfer.get(),
        lim.max_excl.get()
    )?;
    writeln!(
        out,
        "\t\trsv referenced {} rsv exclusive {}",
        lim.rsv_rfer.get(),
        lim.rsv_excl.get()
    )
}

/// `print_raid_stride()`
pub fn print_raid_stride(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    for chunk in data.as_chunks::<{ size_of::<RaidStride>() }>().0 {
        if let Ok((stride, _)) = RaidStride::ref_from_prefix(chunk) {
            writeln!(
                out,
                "\t\tstride devid {} physical {}",
                stride.devid.get(),
                stride.physical.get()
            )?;
        }
    }
    Ok(())
}

/// `btrfs_print_tree()` / `__btrfs_print_leaf()` for a leaf.
pub fn print_leaf(out: &mut impl Write, fs: &Fs, view: &View<'_>) -> io::Result<()> {
    let View::Leaf {
        header,
        items,
        data,
    } = view
    else {
        panic!("print_leaf called on a node");
    };

    let leaf_data_size = (fs.nodesize as usize).saturating_sub(size_of::<Header>());
    let free_space = if let Some(last) = items.last() {
        (last.offset.get() as usize).saturating_sub(std::mem::size_of_val(*items)) as u32
    } else {
        leaf_data_size as u32
    };

    print_header_info(out, header, free_space)?;

    for (i, item) in items.iter().enumerate() {
        write!(out, "\titem {i} ")?;
        print_key(out, &item.key)?;
        writeln!(
            out,
            " itemoff {} itemsize {}",
            item.offset.get(),
            item.size.get()
        )?;

        let Ok(item_payload) = item_data(data, item) else {
            writeln!(out, "\t\titem data out of range")?;
            continue;
        };

        if item.key.r#type == 0 && item.key.objectid.get() == objectid::FREE_SPACE {
            print_free_space_header(out, item_payload)?;
        }

        match KeyType(item.key.r#type) {
            KeyType::CHUNK_ITEM => print_chunk_item(out, item_payload)?,
            KeyType::DEV_ITEM => print_dev_item(out, item_payload)?,
            KeyType::INODE_ITEM => print_inode_item(out, item_payload)?,
            KeyType::INODE_REF => print_inode_ref_item(out, item_payload)?,
            KeyType::INODE_EXTREF => print_inode_extref_item(out, item_payload)?,
            KeyType::DIR_ITEM | KeyType::DIR_INDEX | KeyType::XATTR_ITEM => {
                print_dir_item(out, item_payload)?;
            }
            KeyType::EXTENT_DATA => print_file_extent_item(out, item_payload)?,
            KeyType::DIR_LOG_ITEM | KeyType::DIR_LOG_INDEX => {
                print_dir_log_item(out, item_payload)?;
            }
            KeyType::ROOT_ITEM => print_root_item(out, item_payload)?,
            KeyType::ROOT_REF => print_root_ref(out, item_payload, "ref")?,
            KeyType::ROOT_BACKREF => print_root_ref(out, item_payload, "backref")?,
            KeyType::ORPHAN_ITEM => writeln!(out, "\t\torphan item")?,
            KeyType::BLOCK_GROUP_ITEM => print_block_group_item(out, item_payload)?,
            KeyType::EXTENT_ITEM | KeyType::METADATA_ITEM => {
                print_extent_item(out, &item.key, item_payload)?;
            }
            KeyType::TREE_BLOCK_REF => writeln!(out, "\t\ttree block backref")?,
            KeyType::SHARED_BLOCK_REF => writeln!(out, "\t\tshared block backref")?,
            KeyType::EXTENT_DATA_REF => print_extent_data_ref(out, item_payload)?,
            KeyType::SHARED_DATA_REF => print_shared_data_ref(out, item_payload)?,
            KeyType::EXTENT_OWNER_REF => print_extent_owner_ref(out, item_payload)?,
            KeyType::EXTENT_REF_V0 => writeln!(out, "\t\textent ref v0 (deprecated)")?,
            KeyType::CSUM_ITEM => print_csum_item(out, fs, item.key.offset.get(), item_payload)?,
            KeyType::FREE_SPACE_INFO => print_free_space_info(out, item_payload)?,
            KeyType::FREE_SPACE_EXTENT => writeln!(out, "\t\tfree space extent")?,
            KeyType::FREE_SPACE_BITMAP => writeln!(out, "\t\tfree space bitmap")?,
            KeyType::DEV_EXTENT => print_dev_extent(out, item_payload)?,
            KeyType::UUID_KEY_SUBVOL | KeyType::UUID_KEY_RECEIVED_SUBVOL => {
                print_uuid_item(out, item_payload)?;
            }
            KeyType::QGROUP_STATUS => print_qgroup_status(out, item_payload)?,
            KeyType::QGROUP_INFO => print_qgroup_info(out, item_payload)?,
            KeyType::QGROUP_LIMIT => print_qgroup_limit(out, item_payload)?,
            KeyType::RAID_STRIPE => print_raid_stride(out, item_payload)?,
            _ => {}
        }
    }
    Ok(())
}

/// `btrfs_print_tree()` for any tree block.
pub fn print_tree(out: &mut impl Write, fs: &Fs, view: &View<'_>) -> io::Result<()> {
    match view {
        View::Node { .. } => print_node(out, fs, view),
        View::Leaf { .. } => print_leaf(out, fs, view),
    }
}

/// Dumps an entire tree in BFS order (level by level, left to right).
/// Mirrors C `bfs_print_children()` / `btrfs_print_tree()` with `BTRFS_PRINT_TREE_BFS`.
pub fn dump_tree_bfs(
    out: &mut impl Write,
    fs: &Fs,
    root_bytenr: u64,
    check: &Check,
) -> io::Result<()> {
    let mut queue = VecDeque::new();
    queue.push_back((root_bytenr, *check));

    while let Some((bytenr, check)) = queue.pop_front() {
        let buf = match read_tree_block(fs, bytenr, &check) {
            Ok(buf) => buf,
            Err(e) => {
                error_flushing(out, format!("failed to read tree block at {bytenr}: {e}"));
                continue;
            }
        };

        let view = match block::parse_block(&buf) {
            Ok(view) => view,
            Err(e) => {
                error_flushing(out, format!("corrupted tree block at {bytenr}: {e}"));
                continue;
            }
        };

        match &view {
            View::Node { header, ptrs } => {
                print_node(out, fs, &view)?;
                for ptr in *ptrs {
                    queue.push_back((
                        ptr.blockptr.get(),
                        Check {
                            level: Some(header.level - 1),
                            generation: Some(ptr.generation.get()),
                        },
                    ));
                }
            }
            View::Leaf { .. } => {
                print_leaf(out, fs, &view)?;
            }
        }
    }
    Ok(())
}

/// The `bg_flags_to_str()` of print-tree.c, including how it joins the names.
fn bg_flags_to_str(flags: u64) -> String {
    let mut ret = String::new();
    let mut empty = true;

    if flags & block_group::DATA != 0 {
        empty = false;
        ret.push_str("DATA");
    }
    for (bit, name) in [
        (block_group::METADATA, "METADATA"),
        (block_group::SYSTEM, "SYSTEM"),
        (block_group::METADATA_REMAP, "METADATA_REMAP"),
    ] {
        if flags & bit != 0 {
            if !empty {
                ret.push('|');
            }
            ret.push_str(name);
        }
    }

    // Name of the profile, like `btrfs_bg_type_to_raid_name()`
    let profile = if flags & block_group::RAID10 != 0 {
        "RAID10"
    } else if flags & block_group::RAID1 != 0 {
        "RAID1"
    } else if flags & block_group::RAID1C3 != 0 {
        "RAID1C3"
    } else if flags & block_group::RAID1C4 != 0 {
        "RAID1C4"
    } else if flags & block_group::DUP != 0 {
        "DUP"
    } else if flags & block_group::RAID0 != 0 {
        "RAID0"
    } else if flags & block_group::RAID5 != 0 {
        "RAID5"
    } else if flags & block_group::RAID6 != 0 {
        "RAID6"
    } else {
        "single"
    };
    if !profile.starts_with("SINGLE") {
        ret.push('|');
        ret.push_str(profile);
    }
    ret
}

/// `btrfs_chunk_item_size()`
pub fn chunk_item_size(num_stripes: usize) -> usize {
    size_of::<Chunk>() + size_of::<Stripe>() * num_stripes
}

/// The chunk and its stripes, if the whole item is in `data`.
fn parse_chunk_item(data: &[u8]) -> Option<(&Chunk, &[Stripe])> {
    let (chunk, rest) = Chunk::ref_from_prefix(data).ok()?;
    let num_stripes = usize::from(chunk.num_stripes.get());
    if num_stripes == 0 {
        return None;
    }
    let (stripes, _) = <[Stripe]>::ref_from_prefix_with_elems(rest, num_stripes).ok()?;
    Some((chunk, stripes))
}

fn print_stripe(out: &mut impl Write, index: usize, stripe: &Stripe) -> io::Result<()> {
    writeln!(
        out,
        "\t\t\tstripe {index} devid {} offset {}",
        stripe.devid.get(),
        stripe.offset.get()
    )?;
    writeln!(out, "\t\t\tdev_uuid {}", uuid_unparse(&stripe.dev_uuid))
}

/// `print_chunk_item()`, `data` is the item payload.
pub fn print_chunk_item(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    let Some((chunk, stripes)) = parse_chunk_item(data) else {
        return writeln!(out, "\t\tchunk item invalid");
    };

    writeln!(
        out,
        "\t\tlength {} owner {} stripe_len {} type {}",
        chunk.length.get(),
        chunk.owner.get(),
        chunk.stripe_len.get(),
        bg_flags_to_str(chunk.r#type.get())
    )?;
    writeln!(
        out,
        "\t\tio_align {} io_width {} sector_size {}",
        chunk.io_align.get(),
        chunk.io_width.get(),
        chunk.sector_size.get()
    )?;
    writeln!(
        out,
        "\t\tnum_stripes {} sub_stripes {}",
        chunk.num_stripes.get(),
        chunk.sub_stripes.get()
    )?;
    for (i, stripe) in stripes.iter().enumerate() {
        print_stripe(out, i, stripe)?;
    }
    Ok(())
}

const SUPER_FLAGS: &[(u64, &str)] = &[
    (header_flag::WRITTEN, "WRITTEN"),
    (header_flag::RELOC, "RELOC"),
    (super_flag::CHANGING_FSID, "CHANGING_FSID"),
    (super_flag::CHANGING_FSID_V2, "CHANGING_FSID_V2"),
    (super_flag::SEEDING, "SEEDING"),
    (super_flag::METADUMP, "METADUMP"),
    (super_flag::METADUMP_V2, "METADUMP_V2"),
    (super_flag::CHANGING_BG_TREE, "CHANGING_BG_TREE"),
    (super_flag::CHANGING_DATA_CSUM, "CHANGING_DATA_CSUM"),
    (super_flag::CHANGING_META_CSUM, "CHANGING_META_CSUM"),
];

const COMPAT_RO_FLAGS: &[(u64, &str)] = &[
    (compat_ro::FREE_SPACE_TREE, "FREE_SPACE_TREE"),
    (compat_ro::FREE_SPACE_TREE_VALID, "FREE_SPACE_TREE_VALID"),
    (compat_ro::VERITY, "VERITY"),
    (compat_ro::BLOCK_GROUP_TREE, "BLOCK_GROUP_TREE"),
];

const INCOMPAT_FLAGS: &[(u64, &str)] = &[
    (incompat::MIXED_BACKREF, "MIXED_BACKREF"),
    (incompat::DEFAULT_SUBVOL, "DEFAULT_SUBVOL"),
    (incompat::MIXED_GROUPS, "MIXED_GROUPS"),
    (incompat::COMPRESS_LZO, "COMPRESS_LZO"),
    (incompat::COMPRESS_ZSTD, "COMPRESS_ZSTD"),
    (incompat::BIG_METADATA, "BIG_METADATA"),
    (incompat::EXTENDED_IREF, "EXTENDED_IREF"),
    (incompat::RAID56, "RAID56"),
    (incompat::SKINNY_METADATA, "SKINNY_METADATA"),
    (incompat::NO_HOLES, "NO_HOLES"),
    (incompat::METADATA_UUID, "METADATA_UUID"),
    (incompat::RAID1C34, "RAID1C34"),
    (incompat::ZONED, "ZONED"),
    (incompat::EXTENT_TREE_V2, "EXTENT_TREE_V2"),
    (incompat::RAID_STRIPE_TREE, "RAID_STRIPE_TREE"),
    (incompat::SIMPLE_QUOTA, "SIMPLE_QUOTA"),
    (incompat::REMAP_TREE, "REMAP_TREE"),
];

fn print_readable_flag(out: &mut impl Write, flag: u64, names: &[(u64, &str)]) -> io::Result<()> {
    if flag == 0 {
        return Ok(());
    }
    let mut supported = 0;
    for (bit, _) in names {
        supported |= bit;
    }

    write!(out, "\t\t\t( ")?;
    let mut first = true;
    for (bit, name) in names {
        if flag & bit != 0 {
            if !first {
                write!(out, "|\n\t\t\t  ")?;
            }
            write!(out, "{name} ")?;
            first = false;
        }
    }
    let unknown = flag & !supported;
    if unknown != 0 {
        if !first {
            write!(out, "|\n\t\t\t  ")?;
        }
        write!(out, "unknown flag: 0x{unknown:x} ")?;
    }
    writeln!(out, ")")
}

fn sys_array_too_short(out: &mut impl Write, len: usize, offset: usize) {
    error_flushing(
        out,
        format!("sys_array too short to read {len} bytes at offset {offset}"),
    );
}

fn print_sys_chunk_array(out: &mut impl Write, sb: &SuperBlock) -> io::Result<()> {
    let array_size = sb.sys_chunk_array_size.get() as usize;
    if array_size > limits::SYSTEM_CHUNK_ARRAY_SIZE {
        error_flushing(
            out,
            format!(
                "sys_array_size {array_size} shouldn't exceed {} bytes",
                limits::SYSTEM_CHUNK_ARRAY_SIZE
            ),
        );
        return Ok(());
    }
    let array = &sb.sys_chunk_array[..array_size];

    let mut cur_offset = 0;
    let mut item = 0;
    while cur_offset < array_size {
        let Ok((key, _)) = DiskKey::ref_from_prefix(&array[cur_offset..]) else {
            sys_array_too_short(out, size_of::<DiskKey>(), cur_offset);
            return Ok(());
        };
        cur_offset += size_of::<DiskKey>();

        write!(out, "\titem {item} ")?;
        print_key(out, key)?;
        writeln!(out)?;

        if KeyType(key.r#type) != KeyType::CHUNK_ITEM {
            error_flushing(
                out,
                format!(
                    "unexpected item type {} in sys_array at offset {cur_offset}",
                    key.r#type
                ),
            );
            break;
        }

        // At least one chunk with one stripe must be present
        let Ok((chunk, _)) = Chunk::ref_from_prefix(&array[cur_offset..]) else {
            sys_array_too_short(out, chunk_item_size(1), cur_offset);
            return Ok(());
        };
        let num_stripes = chunk.num_stripes.get() as usize;
        if num_stripes == 0 {
            error_flushing(
                out,
                format!(
                    "invalid number of stripes {num_stripes} in sys_array at offset {cur_offset}"
                ),
            );
            break;
        }
        let len = chunk_item_size(num_stripes);
        if cur_offset + len > array_size {
            sys_array_too_short(out, len, cur_offset);
            return Ok(());
        }
        print_chunk_item(out, &array[cur_offset..cur_offset + len])?;
        cur_offset += len;
        item += 1;
    }
    Ok(())
}

fn print_root_backup(
    out: &mut impl Write,
    backup: &RootBackup,
    extent_tree_v2: bool,
) -> io::Result<()> {
    let extent_tree_str = if extent_tree_v2 {
        "backup_block_group_root"
    } else {
        "backup_extent_root"
    };

    writeln!(
        out,
        "\t\tbackup_tree_root:\t{}\tgen: {}\tlevel: {}",
        backup.tree_root.get(),
        backup.tree_root_gen.get(),
        backup.tree_root_level
    )?;
    writeln!(
        out,
        "\t\tbackup_chunk_root:\t{}\tgen: {}\tlevel: {}",
        backup.chunk_root.get(),
        backup.chunk_root_gen.get(),
        backup.chunk_root_level
    )?;
    writeln!(
        out,
        "\t\t{extent_tree_str}:\t{}\tgen: {}\tlevel: {}",
        backup.extent_root.get(),
        backup.extent_root_gen.get(),
        backup.extent_root_level
    )?;
    writeln!(
        out,
        "\t\tbackup_fs_root:\t\t{}\tgen: {}\tlevel: {}",
        backup.fs_root.get(),
        backup.fs_root_gen.get(),
        backup.fs_root_level
    )?;
    writeln!(
        out,
        "\t\tbackup_dev_root:\t{}\tgen: {}\tlevel: {}",
        backup.dev_root.get(),
        backup.dev_root_gen.get(),
        backup.dev_root_level
    )?;
    writeln!(
        out,
        "\t\tcsum_root:\t{}\tgen: {}\tlevel: {}",
        backup.csum_root.get(),
        backup.csum_root_gen.get(),
        backup.csum_root_level
    )?;
    writeln!(out, "\t\tbackup_total_bytes:\t{}", backup.total_bytes.get())?;
    writeln!(out, "\t\tbackup_bytes_used:\t{}", backup.bytes_used.get())?;
    writeln!(out, "\t\tbackup_num_devices:\t{}", backup.num_devices.get())?;
    writeln!(out)
}

fn print_backup_roots(out: &mut impl Write, sb: &SuperBlock) -> io::Result<()> {
    let extent_tree_v2 = sb.incompat_flags.get() & incompat::EXTENT_TREE_V2 != 0;

    for (i, backup) in sb.super_roots.iter().enumerate() {
        let empty = backup.tree_root.get() == 0 && backup.tree_root_gen.get() == 0;
        if !empty {
            writeln!(out, "\tbackup {i}:")?;
            print_root_backup(out, backup, extent_tree_v2)?;
        }
    }
    Ok(())
}

/// Printable ASCII is shown as is, everything else as '.'
fn printable(byte: u8) -> char {
    if (0x20..0x7f).contains(&byte) {
        byte as char
    } else {
        '.'
    }
}

/// `btrfs_print_superblock()`
pub fn print_superblock(out: &mut impl Write, sb: &SuperBlock, full: bool) -> io::Result<()> {
    let metadata_uuid_present = sb.incompat_flags.get() & incompat::METADATA_UUID != 0;

    let csum_type = sb.csum_type.get();
    write!(out, "csum_type\t\t{csum_type} (")?;
    let csum_size = match csum::info(csum_type) {
        Some(info) => {
            write!(out, "{}", info.name)?;
            info.size
        }
        None => {
            write!(out, "INVALID")?;
            limits::CSUM_SIZE
        }
    };
    writeln!(out, ")")?;
    writeln!(out, "csum_size\t\t{csum_size}")?;

    write!(out, "csum\t\t\t0x")?;
    for byte in &sb.csum[..csum_size] {
        write!(out, "{byte:02x}")?;
    }
    match csum::compute(csum_type, &sb.as_bytes()[limits::CSUM_SIZE..]) {
        None => writeln!(out, " [UNKNOWN CSUM TYPE OR SIZE]")?,
        Some(csum) if csum[..csum_size] == sb.csum[..csum_size] => writeln!(out, " [match]")?,
        Some(_) => writeln!(out, " [DON'T MATCH]")?,
    }

    writeln!(out, "bytenr\t\t\t{}", sb.bytenr.get())?;
    writeln!(out, "flags\t\t\t0x{:x}", sb.flags.get())?;
    print_readable_flag(out, sb.flags.get(), SUPER_FLAGS)?;

    write!(out, "magic\t\t\t")?;
    for byte in sb.magic.as_bytes() {
        write!(out, "{}", printable(*byte))?;
    }
    if sb.magic.get() == magic::BTRFS {
        writeln!(out, " [match]")?;
    } else {
        writeln!(out, " [DON'T MATCH]")?;
    }

    writeln!(out, "fsid\t\t\t{}", uuid_unparse(&sb.fsid))?;
    writeln!(out, "metadata_uuid\t\t{}", uuid_unparse(&sb.metadata_uuid))?;

    write!(out, "label\t\t\t")?;
    for &byte in &sb.label {
        if byte == 0 {
            break;
        }
        write!(out, "{}", printable(byte))?;
    }
    writeln!(out)?;

    writeln!(out, "generation\t\t{}", sb.generation.get())?;
    writeln!(out, "root\t\t\t{}", sb.root.get())?;
    writeln!(out, "sys_array_size\t\t{}", sb.sys_chunk_array_size.get())?;
    writeln!(
        out,
        "chunk_root_generation\t{}",
        sb.chunk_root_generation.get()
    )?;
    writeln!(out, "root_level\t\t{}", sb.root_level)?;
    writeln!(out, "chunk_root\t\t{}", sb.chunk_root.get())?;
    writeln!(out, "chunk_root_level\t{}", sb.chunk_root_level)?;
    writeln!(out, "log_root\t\t{}", sb.log_root.get())?;
    writeln!(
        out,
        "log_root_transid (deprecated)\t{}",
        sb.__unused_log_root_transid.get()
    )?;
    writeln!(out, "log_root_level\t\t{}", sb.log_root_level)?;
    writeln!(out, "total_bytes\t\t{}", sb.total_bytes.get())?;
    writeln!(out, "bytes_used\t\t{}", sb.bytes_used.get())?;
    writeln!(out, "sectorsize\t\t{}", sb.sectorsize.get())?;
    writeln!(out, "nodesize\t\t{}", sb.nodesize.get())?;
    writeln!(out, "leafsize (deprecated)\t{}", sb.__unused_leafsize.get())?;
    writeln!(out, "stripesize\t\t{}", sb.stripesize.get())?;
    writeln!(out, "root_dir\t\t{}", sb.root_dir_objectid.get())?;
    writeln!(out, "num_devices\t\t{}", sb.num_devices.get())?;
    writeln!(out, "compat_flags\t\t0x{:x}", sb.compat_flags.get())?;
    writeln!(out, "compat_ro_flags\t\t0x{:x}", sb.compat_ro_flags.get())?;
    print_readable_flag(out, sb.compat_ro_flags.get(), COMPAT_RO_FLAGS)?;
    writeln!(out, "incompat_flags\t\t0x{:x}", sb.incompat_flags.get())?;
    print_readable_flag(out, sb.incompat_flags.get(), INCOMPAT_FLAGS)?;
    writeln!(out, "cache_generation\t{}", sb.cache_generation.get())?;
    writeln!(
        out,
        "uuid_tree_generation\t{}",
        sb.uuid_tree_generation.get()
    )?;

    let dev_item = &sb.dev_item;
    writeln!(out, "dev_item.uuid\t\t{}", uuid_unparse(&dev_item.uuid))?;
    let expected_fsid = if metadata_uuid_present {
        &sb.metadata_uuid
    } else {
        &sb.fsid
    };
    writeln!(
        out,
        "dev_item.fsid\t\t{} {}",
        uuid_unparse(&dev_item.fsid),
        if dev_item.fsid == *expected_fsid {
            "[match]"
        } else {
            "[DON'T MATCH]"
        }
    )?;
    writeln!(out, "dev_item.type\t\t{}", dev_item.r#type.get())?;
    writeln!(out, "dev_item.total_bytes\t{}", dev_item.total_bytes.get())?;
    writeln!(out, "dev_item.bytes_used\t{}", dev_item.bytes_used.get())?;
    writeln!(out, "dev_item.io_align\t{}", dev_item.io_align.get())?;
    writeln!(out, "dev_item.io_width\t{}", dev_item.io_width.get())?;
    writeln!(out, "dev_item.sector_size\t{}", dev_item.sector_size.get())?;
    writeln!(out, "dev_item.devid\t\t{}", dev_item.devid.get())?;
    writeln!(out, "dev_item.dev_group\t{}", dev_item.dev_group.get())?;
    writeln!(out, "dev_item.seek_speed\t{}", dev_item.seek_speed)?;
    writeln!(out, "dev_item.bandwidth\t{}", dev_item.bandwidth)?;
    writeln!(out, "dev_item.generation\t{}", dev_item.generation.get())?;

    if full {
        writeln!(out, "sys_chunk_array[{}]:", limits::SYSTEM_CHUNK_ARRAY_SIZE)?;
        print_sys_chunk_array(out, sb)?;
        writeln!(out, "backup_roots[{}]:", limits::NUM_BACKUP_ROOTS)?;
        print_backup_roots(out, sb)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use btrfs_rs::disk::block;
    use btrfs_rs::disk::Item;
    use btrfs_rs::sizes::*;
    use zerocopy::FromZeros;

    #[test]
    fn print_node_format() {
        let mut header = Header::new_zeroed();
        header.bytenr = (SZ_1M as u64).into();
        header.level = 1;
        header.nritems = 1.into();
        header.generation = 42.into();
        header.owner = objectid::ROOT_TREE.into();
        header.flags = (header_flag::WRITTEN | (1u64 << backref_rev::SHIFT)).into();
        header.fsid = [0x22; 16];
        header.chunk_tree_uuid = [0x33; 16];

        let mut ptr = KeyPtr::new_zeroed();
        ptr.key.objectid = 256.into();
        ptr.key.r#type = KeyType::INODE_ITEM.0;
        ptr.key.offset = 0.into();
        ptr.blockptr = (2 * SZ_1M as u64).into();
        ptr.generation = 42.into();

        let mut buf = vec![0u8; SZ_16K];
        buf[..size_of::<Header>()].copy_from_slice(header.as_bytes());
        buf[size_of::<Header>()..size_of::<Header>() + size_of::<KeyPtr>()]
            .copy_from_slice(ptr.as_bytes());

        let view = block::parse_block(&buf).unwrap();

        let mut sb = SuperBlock::new_zeroed();
        sb.nodesize = (SZ_16K as u32).into();
        sb.sectorsize = (SZ_4K as u32).into();
        sb.magic = magic::BTRFS.into();

        let fs = Fs {
            superblock: Box::new(sb),
            devices: Vec::new(),
            chunks: Default::default(),
            sectorsize: SZ_4K as u32,
            nodesize: SZ_16K as u32,
            csum_type: 0,
            csum_size: 4,
            metadata_fsid: [0x22; 16],
            tree_root: btrfs_rs::fs::Root::default(),
            chunk_root: btrfs_rs::fs::Root::default(),
        };

        let mut out = Vec::new();
        print_node(&mut out, &fs, &view).unwrap();
        let output = String::from_utf8(out).unwrap();

        assert!(output.contains("node 1048576 level 1 items 1"));
        assert!(output.contains("owner ROOT_TREE"));
        assert!(output.contains("flags 0x1(WRITTEN) backref revision 1"));
        assert!(output.contains("fs uuid 22222222-2222-2222-2222-222222222222"));
        assert!(output.contains("chunk uuid 33333333-3333-3333-3333-333333333333"));
        assert!(output.contains("\tkey (256 INODE_ITEM 0) block 2097152 gen 42"));
    }

    #[test]
    fn print_leaf_format() {
        let mut header = Header::new_zeroed();
        header.bytenr = (SZ_1M as u64).into();
        header.level = 0;
        header.nritems = 2.into();
        header.generation = 42.into();
        header.owner = objectid::CHUNK_TREE.into();
        header.flags = (header_flag::WRITTEN | (1u64 << backref_rev::SHIFT)).into();
        header.fsid = [0x22; 16];
        header.chunk_tree_uuid = [0x33; 16];

        let mut dev = DevItem::new_zeroed();
        dev.devid = 1.into();
        dev.total_bytes = (SZ_1G as u64).into();
        dev.bytes_used = (SZ_1M as u64).into();
        dev.io_align = (SZ_4K as u32).into();
        dev.io_width = (SZ_4K as u32).into();
        dev.sector_size = (SZ_4K as u32).into();
        dev.r#type = 0.into();
        dev.uuid = [0x44; 16];
        dev.fsid = [0x22; 16];

        let mut chunk = Chunk::new_zeroed();
        chunk.length = (SZ_1M as u64).into();
        chunk.owner = 2.into();
        chunk.stripe_len = (SZ_64K as u64).into();
        chunk.r#type = block_group::SYSTEM.into();
        chunk.num_stripes = 1.into();
        chunk.sub_stripes = 1.into();

        let mut stripe = Stripe::new_zeroed();
        stripe.devid = 1.into();
        stripe.offset = 0.into();

        let dev_bytes = dev.as_bytes();
        let chunk_bytes = [chunk.as_bytes(), stripe.as_bytes()].concat();

        let mut buf = vec![0u8; SZ_16K];
        buf[..size_of::<Header>()].copy_from_slice(header.as_bytes());

        let dev_size = dev_bytes.len() as u32;
        let chunk_size = chunk_bytes.len() as u32;

        let dev_off = (SZ_16K - size_of::<Header>()) as u32 - dev_size;
        let chunk_off = dev_off - chunk_size;

        let item0 = Item {
            key: DiskKey {
                objectid: 1.into(),
                r#type: KeyType::DEV_ITEM.0,
                offset: 1.into(),
            },
            offset: dev_off.into(),
            size: dev_size.into(),
        };

        let item1 = Item {
            key: DiskKey {
                objectid: objectid::FIRST_CHUNK_TREE.into(),
                r#type: KeyType::CHUNK_ITEM.0,
                offset: (SZ_1M as u64).into(),
            },
            offset: chunk_off.into(),
            size: chunk_size.into(),
        };

        let items_start = size_of::<Header>();
        buf[items_start..items_start + size_of::<Item>()].copy_from_slice(item0.as_bytes());
        buf[items_start + size_of::<Item>()..items_start + 2 * size_of::<Item>()]
            .copy_from_slice(item1.as_bytes());

        let payload_start = size_of::<Header>() + dev_off as usize;
        buf[payload_start..payload_start + dev_size as usize].copy_from_slice(dev_bytes);
        let chunk_payload_start = size_of::<Header>() + chunk_off as usize;
        buf[chunk_payload_start..chunk_payload_start + chunk_size as usize]
            .copy_from_slice(&chunk_bytes);

        let view = block::parse_block(&buf).unwrap();

        let mut sb = SuperBlock::new_zeroed();
        sb.nodesize = (SZ_16K as u32).into();
        sb.sectorsize = (SZ_4K as u32).into();
        sb.magic = magic::BTRFS.into();

        let fs = Fs {
            superblock: Box::new(sb),
            devices: Vec::new(),
            chunks: Default::default(),
            sectorsize: SZ_4K as u32,
            nodesize: SZ_16K as u32,
            csum_type: 0,
            csum_size: 4,
            metadata_fsid: [0x22; 16],
            tree_root: btrfs_rs::fs::Root::default(),
            chunk_root: btrfs_rs::fs::Root::default(),
        };

        let mut out = Vec::new();
        print_leaf(&mut out, &fs, &view).unwrap();
        let output = String::from_utf8(out).unwrap();

        assert!(output.contains("leaf 1048576 items 2 free space"));
        assert!(output.contains("owner CHUNK_TREE"));
        assert!(output.contains("\titem 0 key (DEV_ITEMS DEV_ITEM 1)"));
        assert!(output.contains("devid 1 total_bytes 1073741824 bytes_used 1048576"));
        assert!(output.contains("\titem 1 key (FIRST_CHUNK_TREE CHUNK_ITEM 1048576)"));
        assert!(output.contains("length 1048576 owner 2 stripe_len 65536 type SYSTEM"));
    }

    #[test]
    fn print_subvolume_tree_items() {
        let mut out = Vec::new();

        let mut inode = InodeItem::new_zeroed();
        inode.generation = 1.into();
        inode.size = 100.into();
        inode.nbytes = 4096.into();
        inode.nlink = 1.into();
        inode.mode = 0o100644.into();
        print_inode_item(&mut out, inode.as_bytes()).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("generation 1 transid 0 size 100 nbytes 4096"));
        assert!(s.contains("mode 100644 links 1"));

        let mut out = Vec::new();
        let mut di = DirItem::new_zeroed();
        di.location.objectid = 257.into();
        di.location.r#type = KeyType::INODE_ITEM.0;
        di.name_len = 4.into();
        di.r#type = file_type::REG_FILE;
        let mut di_bytes = di.as_bytes().to_vec();
        di_bytes.extend_from_slice(b"test");
        print_dir_item(&mut out, &di_bytes).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("location key (257 INODE_ITEM 0) type FILE"));
        assert!(s.contains("name: test"));

        let mut out = Vec::new();
        let mut fe = FileExtentItem::new_zeroed();
        fe.generation = 5.into();
        fe.ram_bytes = 4096.into();
        fe.r#type = file_extent_type::REG;
        fe.disk_bytenr = (SZ_1M as u64).into();
        fe.disk_num_bytes = 4096.into();
        fe.num_bytes = 4096.into();
        print_file_extent_item(&mut out, fe.as_bytes()).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("generation 5 type 1 (regular)"));
        assert!(s.contains("extent data disk byte 1048576 nr 4096"));
    }

    #[test]
    fn print_root_tree_items() {
        let mut out = Vec::new();
        let mut ri = RootItem::new_zeroed();
        ri.generation = 1.into();
        ri.generation_v2 = 1.into();
        ri.bytenr = (SZ_1M as u64).into();
        ri.level = 0;
        ri.flags = root_flag::SUBVOL_RDONLY.into();
        ri.uuid = [0x55; 16];
        print_root_item(&mut out, ri.as_bytes()).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("generation 1 root_dirid 0 bytenr 1048576"));
        assert!(s.contains("flags 0x1(RDONLY)"));
        assert!(s.contains("level 0 generation_v2 1"));
        assert!(s.contains("uuid 55555555-5555-5555-5555-555555555555"));

        let mut out = Vec::new();
        let mut rr = RootRef::new_zeroed();
        rr.dirid = 256.into();
        rr.sequence = 1.into();
        rr.name_len = 8.into();
        let mut rr_bytes = rr.as_bytes().to_vec();
        rr_bytes.extend_from_slice(b"subvol_1");
        print_root_ref(&mut out, &rr_bytes, "ref").unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("root ref key dirid 256 sequence 1 name subvol_1"));
    }

    #[test]
    fn print_extent_tree_items() {
        let mut out = Vec::new();
        let mut bgi = BlockGroupItem::new_zeroed();
        bgi.used = (SZ_1M as u64).into();
        bgi.chunk_objectid = 256.into();
        bgi.flags = block_group::METADATA.into();
        print_block_group_item(&mut out, bgi.as_bytes()).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("block group used 1048576 chunk_objectid 256 flags METADATA"));

        let mut out = Vec::new();
        let key = DiskKey {
            objectid: (SZ_1M as u64).into(),
            r#type: KeyType::METADATA_ITEM.0,
            offset: 0.into(),
        };
        let mut ei = ExtentItem::new_zeroed();
        ei.refs = 1.into();
        ei.generation = 5.into();
        ei.flags = (extent_flag::TREE_BLOCK | extent_flag::FULL_BACKREF).into();
        let mut ei_bytes = ei.as_bytes().to_vec();
        let mut iref = ExtentInlineRef::new_zeroed();
        iref.r#type = KeyType::TREE_BLOCK_REF.0;
        iref.offset = objectid::FS_TREE.into();
        ei_bytes.extend_from_slice(iref.as_bytes());

        print_extent_item(&mut out, &key, &ei_bytes).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("refs 1 gen 5 flags TREE_BLOCK|FULL_BACKREF"));
        assert!(s.contains("tree block skinny level 0"));
        assert!(s.contains("tree block backref root FS_TREE"));
    }

    #[test]
    fn print_remaining_tree_items() {
        let mut sb = SuperBlock::new_zeroed();
        sb.nodesize = (SZ_16K as u32).into();
        sb.sectorsize = (SZ_4K as u32).into();
        sb.magic = magic::BTRFS.into();

        let fs = Fs {
            superblock: Box::new(sb),
            devices: Vec::new(),
            chunks: Default::default(),
            sectorsize: SZ_4K as u32,
            nodesize: SZ_16K as u32,
            csum_type: 0,
            csum_size: 4,
            metadata_fsid: [0x22; 16],
            tree_root: btrfs_rs::fs::Root::default(),
            chunk_root: btrfs_rs::fs::Root::default(),
        };

        let mut out = Vec::new();
        let csum_data = [0u8; 8];
        print_csum_item(&mut out, &fs, 1048576, &csum_data).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("range start 1048576 length 8192"));

        let mut out = Vec::new();
        let mut de = DevExtent::new_zeroed();
        de.chunk_tree = 3.into();
        de.chunk_objectid = 256.into();
        de.chunk_offset = 1048576.into();
        de.length = 2097152.into();
        print_dev_extent(&mut out, de.as_bytes()).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("dev extent chunk_tree 3"));
        assert!(s.contains("chunk_objectid 256 chunk_offset 1048576 length 2097152"));

        let mut out = Vec::new();
        let mut qg = QgroupStatusItem::new_zeroed();
        qg.version = 1.into();
        qg.generation = 10.into();
        qg.flags = 1.into();
        print_qgroup_status(&mut out, qg.as_bytes()).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("version 1 generation 10 flags 0x1 rescan 0"));
    }
}
