//! Checksum types, as listed in `btrfs_csums[]`.

use crate::disk::consts::{csum_type, limits};
use blake2::digest::consts::U32;
use blake2::{Blake2b, Digest};
use sha2::Sha256;

pub struct Info {
    pub name: &'static str,
    pub size: usize,
}

pub fn info(csum_type: u16) -> Option<Info> {
    match csum_type {
        csum_type::CRC32 => Some(Info {
            name: "crc32c",
            size: 4,
        }),
        csum_type::XXHASH => Some(Info {
            name: "xxhash64",
            size: 8,
        }),
        csum_type::SHA256 => Some(Info {
            name: "sha256",
            size: 32,
        }),
        csum_type::BLAKE2 => Some(Info {
            name: "blake2b",
            size: 32,
        }),
        _ => None,
    }
}

/// The checksum of `data`, padded with zeros to `CSUM_SIZE`. `None` for an
/// unknown type.
pub fn compute(csum_type: u16, data: &[u8]) -> Option<[u8; limits::CSUM_SIZE]> {
    let mut out = [0u8; limits::CSUM_SIZE];
    match csum_type {
        csum_type::CRC32 => out[..4].copy_from_slice(&crc32c::crc32c(data).to_le_bytes()),
        csum_type::XXHASH => {
            out[..8].copy_from_slice(&xxhash_rust::xxh64::xxh64(data, 0).to_le_bytes())
        }
        csum_type::SHA256 => out.copy_from_slice(&Sha256::digest(data)),
        csum_type::BLAKE2 => out.copy_from_slice(&Blake2b::<U32>::digest(data)),
        _ => return None,
    }
    Some(out)
}
