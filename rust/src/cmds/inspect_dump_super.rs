//! `btrfs-rs inspect-internal dump-super`, see `cmds/inspect-dump-super.c`.
//!
//! The deprecated options of the C version are not supported: `-i`, and `-s`
//! with a byte offset (use `--bytenr`).

use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::os::unix::fs::{FileExt, FileTypeExt};
use std::path::{Path, PathBuf};

use btrfs_rs::disk::consts::{magic, super_offset, SUPER_INFO_SIZE, SUPER_MIRROR_MAX};
use btrfs_rs::disk::SuperBlock;
use clap::Args as ClapArgs;
use zerocopy::{FromZeros, IntoBytes};

use super::{Failed, Result};
use crate::messages::{error, error_flushing, strerror};
use crate::print_tree::print_superblock;

#[derive(ClapArgs)]
#[command(override_usage = "btrfs-rs inspect-internal dump-super [options] device [device...]")]
pub struct Args {
    /// print full superblock information, backup roots etc.
    #[arg(short, long)]
    full: bool,

    /// print information about all superblocks
    #[arg(short, long, conflicts_with_all = ["mirror", "bytenr"])]
    all: bool,

    /// specify which copy to print out (values: 0, 1, 2)
    #[arg(
        short = 's',
        long = "super",
        value_name = "NUMBER",
        value_parser = clap::value_parser!(u8).range(..3),
        conflicts_with = "bytenr"
    )]
    mirror: Option<u8>,

    /// attempt to dump superblocks with bad magic
    #[arg(short = 'F', long)]
    force: bool,

    /// specify alternate superblock offset
    #[arg(long, value_name = "BYTENR")]
    bytenr: Option<u64>,

    #[arg(required = true, value_name = "device")]
    devices: Vec<PathBuf>,
}

fn load_and_dump_sb(
    out: &mut impl Write,
    path: &Path,
    sb_bytenr: u64,
    full: bool,
    force: bool,
) -> Result {
    let name = path.display();

    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(e) => {
            error_flushing(out, format!("cannot open {name}: {}", strerror(&e)));
            return Err(Failed);
        }
    };
    let file_type = match file.metadata() {
        Ok(metadata) => metadata.file_type(),
        Err(e) => {
            error_flushing(
                out,
                format!(
                    "unable to stat {name} to when loading superblock: {}",
                    strerror(&e)
                ),
            );
            return Err(Failed);
        }
    };
    if file_type.is_block_device() || file_type.is_file() {
        let last_byte = match file.seek(SeekFrom::End(0)) {
            Ok(last_byte) => last_byte,
            Err(e) => {
                error_flushing(
                    out,
                    format!("cannot read end of file {name}: {}", strerror(&e)),
                );
                return Err(Failed);
            }
        };
        // No such superblock copy on a device this small
        if sb_bytenr > last_byte {
            return Ok(());
        }
    }

    let mut sb = SuperBlock::new_zeroed();
    match file.read_at(sb.as_mut_bytes(), sb_bytenr) {
        Ok(SUPER_INFO_SIZE) => {}
        // The device is too short for this copy
        Ok(0) => return Ok(()),
        Ok(read) => {
            error_flushing(
                out,
                format!(
                    "failed to read the superblock on {name} at {sb_bytenr} read {read}/{SUPER_INFO_SIZE} bytes"
                ),
            );
            error("error = 'Success', errno = 0");
            return Err(Failed);
        }
        Err(e) => {
            error_flushing(
                out,
                format!(
                    "failed to read the superblock on {name} at {sb_bytenr} read {}/{SUPER_INFO_SIZE} bytes",
                    u64::MAX
                ),
            );
            error(format!(
                "error = '{}', errno = {}",
                strerror(&e),
                e.raw_os_error().unwrap_or(0)
            ));
            return Err(Failed);
        }
    }

    writeln!(out, "superblock: bytenr={sb_bytenr}, device={name}")?;
    writeln!(
        out,
        "---------------------------------------------------------"
    )?;
    if sb.magic.get() != magic::BTRFS && !force {
        error_flushing(
            out,
            format!(
                "bad magic on superblock on {name} at {sb_bytenr} (use --force to dump it anyway)"
            ),
        );
        return Err(Failed);
    }
    print_superblock(out, &sb, full)?;
    writeln!(out)?;
    Ok(())
}

pub fn run(args: Args) -> Result {
    let sb_bytenr = match (args.mirror, args.bytenr) {
        (Some(mirror), _) => super_offset(usize::from(mirror)),
        (None, Some(bytenr)) => bytenr,
        (None, None) => super_offset(0),
    };
    let mut out = BufWriter::new(io::stdout().lock());

    for path in &args.devices {
        if args.all {
            for mirror in 0..SUPER_MIRROR_MAX {
                let sb_bytenr = super_offset(mirror);
                load_and_dump_sb(&mut out, path, sb_bytenr, args.full, args.force)?;
            }
        } else {
            load_and_dump_sb(&mut out, path, sb_bytenr, args.full, args.force)?;
        }
    }
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A device file with one superblock at the primary location, removed on
    /// drop.
    struct TestDevice(PathBuf);

    impl TestDevice {
        fn new(name: &str, magic: u64) -> TestDevice {
            let path =
                std::env::temp_dir().join(format!("btrfs-rs-{}-{name}.img", std::process::id()));
            let mut sb = SuperBlock::new_zeroed();
            sb.magic = magic.into();

            let mut image = vec![0u8; super_offset(0) as usize];
            image.extend_from_slice(sb.as_bytes());
            std::fs::write(&path, image).unwrap();
            TestDevice(path)
        }

        /// The result, and the number of bytes written
        fn dump(&self, bytenr: u64, force: bool) -> (Result, usize) {
            let mut out = Vec::new();
            let result = load_and_dump_sb(&mut out, &self.0, bytenr, false, force);
            (result, out.len())
        }
    }

    impl Drop for TestDevice {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    #[test]
    fn bad_magic_needs_force() {
        let device = TestDevice::new("magic", 0);
        assert!(device.dump(super_offset(0), false).0.is_err());
        assert!(device.dump(super_offset(0), true).0.is_ok());
    }

    #[test]
    fn a_copy_beyond_the_end_of_the_device_is_skipped() {
        let device = TestDevice::new("end", magic::BTRFS);
        let (result, written) = device.dump(super_offset(1), false);
        assert!(result.is_ok());
        assert_eq!(written, 0);
    }

    #[test]
    fn a_partial_copy_is_an_error() {
        let device = TestDevice::new("partial", magic::BTRFS);
        assert!(device.dump(super_offset(0) + 100, false).0.is_err());
    }
}
