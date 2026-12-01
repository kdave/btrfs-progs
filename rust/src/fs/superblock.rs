//! Reading and checking the superblock, see `btrfs_read_dev_super()` and
//! `btrfs_check_super()`.

use std::fs::File;
use std::io::ErrorKind;
use std::os::unix::fs::FileExt;
use std::path::Path;

use crate::disk::consts::{incompat, limits, magic, super_flag};
use crate::disk::{csum, SuperBlock};
use zerocopy::{FromZeros, IntoBytes};

use crate::fs::error::{Error, Result};

fn format_csum(csum: &[u8]) -> String {
    let mut s = String::from("0x");
    for byte in csum {
        s.push_str(&format!("{byte:02x}"));
    }
    s
}

/// Read the superblock copy at `bytenr` of a device and check it.
pub fn read_superblock(file: &File, path: &Path, bytenr: u64) -> Result<Box<SuperBlock>> {
    let mut sb = Box::new(SuperBlock::new_zeroed());
    match file.read_exact_at(sb.as_mut_bytes(), bytenr) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::UnexpectedEof => {
            return Err(Error::Corrupt(format!(
                "{}: no superblock at {bytenr}, the device is too small",
                path.display()
            )));
        }
        Err(source) => {
            return Err(Error::Io {
                path: path.to_path_buf(),
                source,
            });
        }
    }

    if let Err(msg) = check_superblock(&sb, bytenr) {
        return Err(Error::Corrupt(format!("{}: {msg}", path.display())));
    }
    Ok(sb)
}

/// `btrfs_check_super()`, and that the superblock is where it says it is.
pub fn check_superblock(sb: &SuperBlock, bytenr: u64) -> std::result::Result<(), String> {
    if sb.bytenr.get() != bytenr {
        return Err(format!(
            "superblock bytenr mismatch, want={bytenr}, have={}",
            sb.bytenr.get()
        ));
    }
    if sb.magic.get() != magic::BTRFS {
        return Err("superblock magic doesn't match".to_string());
    }

    let csum_type = sb.csum_type.get();
    let Some(info) = csum::info(csum_type) else {
        return Err(format!("unsupported checksum algorithm {csum_type}"));
    };
    let Some(found) = csum::compute(csum_type, &sb.as_bytes()[limits::CSUM_SIZE..]) else {
        return Err(format!("unsupported checksum algorithm {csum_type}"));
    };
    if found[..info.size] != sb.csum[..info.size] {
        return Err(format!(
            "superblock checksum mismatch: wanted {} found {}",
            format_csum(&sb.csum[..info.size]),
            format_csum(&found[..info.size])
        ));
    }

    check_sb_members(sb)
}

/// The checks of `btrfs_check_super()` after the checksum.
fn check_sb_members(sb: &SuperBlock) -> std::result::Result<(), String> {
    let sectorsize = sb.sectorsize.get();
    if !sectorsize.is_power_of_two()
        || (sectorsize as usize) < limits::SECTORSIZE_MIN
        || (sectorsize as usize) > limits::SECTORSIZE_MAX
    {
        return Err(format!("invalid sectorsize: {sectorsize}"));
    }
    let nodesize = sb.nodesize.get();
    if nodesize < sectorsize
        || !nodesize.is_multiple_of(sectorsize)
        || (nodesize as usize) > limits::NODESIZE_MAX
    {
        return Err(format!("invalid nodesize: {nodesize}"));
    }
    for (name, bytenr) in [
        ("tree_root", sb.root.get()),
        ("chunk_root", sb.chunk_root.get()),
        ("log_root", sb.log_root.get()),
    ] {
        // Only require the tree block to be aligned to sectorsize.
        // As we can still have unaligned metadata chunks from convert,
        // that is only aligned to sectorsize but not to nodesize.
        if !bytenr.is_multiple_of(u64::from(sectorsize)) {
            return Err(format!("{name} block unaligned: {bytenr}"));
        }
    }
    if sb.bytes_used.get() < 6 * u64::from(nodesize) {
        return Err(format!("invalid bytes_used {}", sb.bytes_used.get()));
    }
    let stripesize = sb.stripesize.get();
    if stripesize != sectorsize {
        return Err(format!("invalid stripesize {stripesize}"));
    }

    let has_metadata_uuid = sb.incompat_flags.get() & incompat::METADATA_UUID != 0;
    if (has_metadata_uuid && sb.dev_item.fsid != sb.metadata_uuid)
        || (!has_metadata_uuid && sb.dev_item.fsid != sb.fsid)
    {
        return Err("dev_item UUID does not match fsid".to_string());
    }
    if sb.num_devices.get() == 0 {
        return Err(format!("invalid num_devices {}", sb.num_devices.get()));
    }

    // It must hold at least one key and one chunk
    let array_size = sb.sys_chunk_array_size.get();
    if (array_size as usize) > limits::SYSTEM_CHUNK_ARRAY_SIZE {
        return Err(format!("invalid system chunk array size {}", array_size));
    }
    let min_array_size = size_of::<crate::disk::DiskKey>() + size_of::<crate::disk::Chunk>();
    if (array_size as usize) < min_array_size {
        return Err(format!(
            "system chunk array too small {array_size} < {min_array_size}"
        ));
    }
    Ok(())
}

/// Features that this implementation can not deal with, as an error.
pub fn check_compatibility(sb: &SuperBlock) -> Result<()> {
    if sb.flags.get() & super_flag::CHANGING_FSID != 0 {
        return Err(Error::Incompatible(
            "filesystem UUID change in progress".to_string(),
        ));
    }

    let known = incompat::MIXED_BACKREF
        | incompat::DEFAULT_SUBVOL
        | incompat::MIXED_GROUPS
        | incompat::COMPRESS_LZO
        | incompat::COMPRESS_ZSTD
        | incompat::BIG_METADATA
        | incompat::EXTENDED_IREF
        | incompat::RAID56
        | incompat::SKINNY_METADATA
        | incompat::NO_HOLES
        | incompat::METADATA_UUID
        | incompat::RAID1C34
        | incompat::ZONED
        | incompat::EXTENT_TREE_V2
        | incompat::RAID_STRIPE_TREE
        | incompat::ENCRYPT
        | incompat::SIMPLE_QUOTA;
    let unknown = sb.incompat_flags.get() & !known;
    if unknown != 0 {
        return Err(Error::Incompatible(format!(
            "incompat features 0x{unknown:x}"
        )));
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::disk::consts::csum_type;
    use crate::sizes::*;

    /// A superblock that passes the checks, for one device and nothing else.
    pub fn valid_superblock() -> SuperBlock {
        let mut sb = SuperBlock::new_zeroed();
        sb.bytenr = crate::disk::consts::SUPER_INFO_OFFSET.into();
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
        sb.sys_chunk_array_size = ((size_of::<crate::disk::DiskKey>()
            + size_of::<crate::disk::Chunk>()
            + size_of::<crate::disk::Stripe>()) as u32)
            .into();
        update_csum(&mut sb);
        sb
    }

    pub fn update_csum(sb: &mut SuperBlock) {
        let csum = csum::compute(sb.csum_type.get(), &sb.as_bytes()[limits::CSUM_SIZE..]).unwrap();
        sb.csum = csum;
    }

    const BYTENR: u64 = crate::disk::consts::SUPER_INFO_OFFSET;

    #[test]
    fn valid_superblock_passes() {
        assert_eq!(check_superblock(&valid_superblock(), BYTENR), Ok(()));
    }

    #[test]
    fn damaged_superblock_fails() {
        let mut sb = valid_superblock();
        sb.csum[0] ^= 1;
        assert!(check_superblock(&sb, BYTENR).is_err());

        let mut sb = valid_superblock();
        sb.magic = 0.into();
        update_csum(&mut sb);
        assert!(check_superblock(&sb, BYTENR).is_err());

        let mut sb = valid_superblock();
        sb.nodesize = 1000.into();
        update_csum(&mut sb);
        assert!(check_superblock(&sb, BYTENR).is_err());

        // The copy is not where it claims to be
        assert!(check_superblock(&valid_superblock(), BYTENR + (SZ_4K as u64)).is_err());
    }

    #[test]
    fn unknown_incompat_features_are_not_supported() {
        let mut sb = valid_superblock();
        assert!(check_compatibility(&sb).is_ok());
        sb.incompat_flags = (1u64 << 40).into();
        assert!(matches!(
            check_compatibility(&sb),
            Err(Error::Incompatible(_))
        ));

        let mut sb = valid_superblock();
        sb.incompat_flags = incompat::REMAP_TREE.into();
        assert!(matches!(
            check_compatibility(&sb),
            Err(Error::Incompatible(_))
        ));
    }
}
