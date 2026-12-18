//! Reading tree blocks, see `read_tree_block()`.

use crate::disk::block::{self, header};
use crate::disk::consts::limits;
use crate::disk::csum;

use crate::fs::error::{Error, Result};
use crate::fs::volumes::{map_read, num_copies, ChunkEntry};
use crate::fs::Fs;

/// What the parent of a tree block, or the superblock, says about it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Check {
    pub level: Option<u8>,
    pub generation: Option<u64>,
}

fn format_csum(csum: &[u8]) -> String {
    let mut s = String::from("0x");
    for byte in csum {
        s.push_str(&format!("{byte:02x}"));
    }
    s
}

fn bad_block(bytenr: u64, msg: impl std::fmt::Display) -> Error {
    Error::Corrupt(format!("bad tree block {bytenr}, {msg}"))
}

/// The checksum, `check_tree_block()` and the checks of the parent.
fn check_tree_block(fs: &Fs, buf: &[u8], bytenr: u64, check: &Check) -> Result<()> {
    let found = csum::compute(fs.csum_type, &buf[limits::CSUM_SIZE..])
        .ok_or_else(|| Error::Incompatible(format!("checksum algorithm {}", fs.csum_type)))?;
    if found[..fs.csum_size] != buf[..fs.csum_size] {
        return Err(Error::Corrupt(format!(
            "checksum verify failed on {bytenr} wanted {} found {}",
            format_csum(&buf[..fs.csum_size]),
            format_csum(&found[..fs.csum_size])
        )));
    }

    let view = match block::parse_block(buf) {
        Ok(view) => view,
        Err(e) => return Err(bad_block(bytenr, e)),
    };
    let header = header(&view);
    if header.bytenr.get() != bytenr {
        return Err(bad_block(
            bytenr,
            format!(
                "bytenr mismatch, want={bytenr}, have={}",
                header.bytenr.get()
            ),
        ));
    }
    if header.fsid != fs.metadata_fsid {
        return Err(bad_block(bytenr, "fsid mismatch"));
    }
    if usize::from(header.level) >= limits::MAX_LEVEL {
        return Err(bad_block(
            bytenr,
            format!("bad level, {} > {}", header.level, limits::MAX_LEVEL),
        ));
    }
    if let Some(level) = check.level {
        if header.level != level {
            return Err(bad_block(
                bytenr,
                format!("level mismatch, want={level}, have={}", header.level),
            ));
        }
    }
    if let Some(generation) = check.generation {
        if header.generation.get() != generation {
            return Err(Error::Corrupt(format!(
                "parent transid verify failed on {bytenr} wanted {generation} found {}",
                header.generation.get()
            )));
        }
    }
    Ok(())
}

fn read_mirror(
    fs: &Fs,
    entry: &ChunkEntry,
    bytenr: u64,
    mirror: usize,
    check: &Check,
) -> Result<Vec<u8>> {
    let nodesize = fs.nodesize as usize;
    let Some(mapping) = map_read(entry, bytenr, mirror) else {
        return Err(Error::Incompatible(format!(
            "no way to read the tree block {bytenr}, mirror {mirror}"
        )));
    };
    if mapping.len < nodesize as u64 {
        return Err(bad_block(bytenr, "it crosses a stripe boundary"));
    }
    let Some(device) = fs.device(mapping.devid) else {
        return Err(Error::DeviceMissing(mapping.devid));
    };

    let mut buf = vec![0u8; nodesize];
    device.read_at(&mut buf, mapping.physical)?;
    check_tree_block(fs, &buf, bytenr, check)?;
    Ok(buf)
}

/// Read the tree block at the logical address `bytenr`, from the first copy
/// that is good.
pub fn read_tree_block(fs: &Fs, bytenr: u64, check: &Check) -> Result<Vec<u8>> {
    let sectorsize = u64::from(fs.sectorsize);
    if bytenr < sectorsize || !bytenr.is_multiple_of(sectorsize) {
        return Err(Error::Corrupt(format!(
            "tree block bytenr {bytenr} is not aligned to sectorsize {sectorsize}"
        )));
    }
    let Some(entry) = fs.chunks.lookup(bytenr) else {
        return Err(Error::Corrupt(format!(
            "no chunk maps the tree block {bytenr}"
        )));
    };

    // There is at least one copy
    let copies = num_copies(entry);
    let mut mirror = 0;
    loop {
        match read_mirror(fs, entry, bytenr, mirror, check) {
            Ok(buf) => return Ok(buf),
            Err(e) if mirror + 1 >= copies => return Err(e),
            Err(_) => mirror += 1,
        }
    }
}
