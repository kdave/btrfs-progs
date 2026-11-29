//! The devices of a filesystem.

use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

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
