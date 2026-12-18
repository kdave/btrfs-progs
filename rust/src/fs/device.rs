//! The devices of a filesystem.

use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

use libblkid_rs::BlkidCache;

use crate::disk::consts::super_offset;
use crate::disk::SuperBlock;

use crate::fs::error::{Error, Result};
use crate::fs::superblock::read_superblock;

pub struct Device {
    pub devid: u64,
    pub path: PathBuf,
    file: File,
}

impl Device {
    pub fn read_at(&self, buf: &mut [u8], offset: u64) -> Result<()> {
        if let Err(source) = self.file.read_exact_at(buf, offset) {
            return Err(Error::Io {
                path: self.path.clone(),
                source,
            });
        }
        Ok(())
    }
}

/// Open a device and read the superblock at `sb_bytenr` of it. The device id
/// is the one in the superblock.
pub fn open_device(path: &Path, sb_bytenr: u64) -> Result<(Device, Box<SuperBlock>)> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(source) => {
            return Err(Error::Io {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    let sb = read_superblock(&file, path, sb_bytenr)?;

    let device = Device {
        devid: sb.dev_item.devid.get(),
        path: path.to_path_buf(),
        file,
    };
    Ok((device, sb))
}

/// Query all devices recognized as Btrfs by `libblkid`, like `btrfs_scan_devices()`.
pub fn scan_btrfs_devices_blkid() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let Ok(mut cache) = BlkidCache::get_cache(None) else {
        return paths;
    };
    if cache.probe_all().is_err() {
        return paths;
    }
    let Ok(iter) = cache.iter().search("TYPE", "btrfs") else {
        return paths;
    };
    for dev in iter {
        if let Ok(path) = dev.devname() {
            paths.push(path);
        }
    }
    paths
}

/// Scan for other devices belonging to the filesystem of `superblock` using
/// `libblkid-rs`, like `btrfs_scan_devices()`.
pub fn scan_devices(
    first_device_path: &Path,
    superblock: &SuperBlock,
    known_devices: &mut Vec<Device>,
) {
    let target_count = superblock.num_devices.get() as usize;
    if known_devices.len() >= target_count {
        return;
    }

    let sb_bytenr = super_offset(0);
    for path in scan_btrfs_devices_blkid() {
        if path == first_device_path {
            continue;
        }

        let Ok((device, sb)) = open_device(&path, sb_bytenr) else {
            continue;
        };

        if sb.fsid != superblock.fsid || sb.metadata_uuid != superblock.metadata_uuid {
            continue;
        }

        if known_devices.iter().any(|d| d.devid == device.devid) {
            continue;
        }

        known_devices.push(device);
        if known_devices.len() >= target_count {
            break;
        }
    }
}
