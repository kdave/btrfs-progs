//! The mapping of logical addresses to the devices, see `volumes.c`.

use std::collections::BTreeMap;

use crate::disk::consts::{block_group, objectid};
use crate::disk::{Chunk, DiskKey, KeyType, Stripe, SuperBlock};
use crate::sizes::*;
use zerocopy::FromBytes;

use crate::fs::error::{Error, Result};

const STRIPE_LEN: u64 = SZ_64K as u64;

pub struct StripeLoc {
    pub devid: u64,
    pub physical: u64,
}

/// A chunk, what `struct map_lookup` is in the C code.
pub struct ChunkEntry {
    /// The logical address
    pub start: u64,
    pub length: u64,
    /// The type and the profile, `btrfs_chunk.type`
    pub flags: u64,
    pub stripe_len: u64,
    pub sub_stripes: usize,
    pub stripes: Vec<StripeLoc>,
}

/// Where a range of a chunk is stored.
#[derive(Debug, PartialEq, Eq)]
pub struct Mapping {
    pub devid: u64,
    pub physical: u64,
    /// How many bytes from here are contiguous on the device.
    pub len: u64,
}

#[derive(Default)]
pub struct ChunkMap {
    entries: BTreeMap<u64, ChunkEntry>,
}

impl ChunkMap {
    /// Add a chunk, unless a chunk starts at the same address already.
    pub fn insert(&mut self, entry: ChunkEntry) {
        self.entries.entry(entry.start).or_insert(entry);
    }

    /// The chunk that has the logical address.
    pub fn lookup(&self, logical: u64) -> Option<&ChunkEntry> {
        let (_, entry) = self.entries.range(..=logical).next_back()?;
        (logical - entry.start < entry.length).then_some(entry)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &ChunkEntry> {
        self.entries.values()
    }
}

fn nr_parity(flags: u64) -> usize {
    if flags & block_group::RAID6 != 0 {
        2
    } else if flags & block_group::RAID5 != 0 {
        1
    } else {
        0
    }
}

/// How many copies of the data there are, so how many mirrors can be read.
pub fn num_copies(entry: &ChunkEntry) -> usize {
    match entry.flags & block_group::PROFILE_MASK {
        block_group::RAID1C4 => 4,
        block_group::RAID1C3 => 3,
        block_group::RAID1 | block_group::DUP | block_group::RAID10 => 2,
        // RAID56 rebuild from the parity is not supported.
        _ => 1,
    }
}

/// Read version of `btrfs_map_block()`.
///
/// Note that, mirror 0 no longer means auto-select. Mirror 0 really means
/// the first mirror.
pub fn map_read(entry: &ChunkEntry, logical: u64, mirror: usize) -> Option<Mapping> {
    if mirror >= num_copies(entry) {
        return None;
    }
    let num_stripes = entry.stripes.len() as u64;
    let offset = logical.checked_sub(entry.start)?;
    if num_stripes == 0 || offset >= entry.length {
        return None;
    }

    let mut stripe_nr = offset / entry.stripe_len;
    let stripe_offset = offset % entry.stripe_len;
    let flags = entry.flags;

    let stripe_index: usize;
    if flags & block_group::RAID1_MASK != 0 || flags & block_group::DUP != 0 {
        stripe_index = mirror;
    } else if flags & block_group::RAID10 != 0 {
        let factor = num_stripes / entry.sub_stripes as u64;
        stripe_index = (stripe_nr % factor) as usize * entry.sub_stripes + mirror;
        stripe_nr /= factor;
    } else if flags & block_group::RAID56_MASK != 0 {
        let nr_data = num_stripes - nr_parity(flags) as u64;
        let index = stripe_nr % nr_data;
        stripe_nr /= nr_data;
        // The parity is spread over the devices
        stripe_index = ((stripe_nr + index) % num_stripes) as usize;
    } else {
        // Single and RAID0
        stripe_index = (stripe_nr % num_stripes) as usize;
        stripe_nr /= num_stripes;
    }

    let stripe = entry.stripes.get(stripe_index)?;
    Some(Mapping {
        devid: stripe.devid,
        physical: stripe.physical + stripe_nr * entry.stripe_len + stripe_offset,
        len: entry.stripe_len - stripe_offset,
    })
}

/// `btrfs_chunk_item_size()`
pub fn chunk_item_size(num_stripes: usize) -> usize {
    size_of::<Chunk>() + size_of::<Stripe>() * num_stripes
}

/// The profile of a chunk: the number of copies and of parity stripes, and if
/// `num_stripes` and `sub_stripes` are valid for it.
fn profile_is_valid(flags: u64, num_stripes: u16, sub_stripes: u16) -> bool {
    match flags & block_group::PROFILE_MASK {
        block_group::RAID0 => true,
        block_group::RAID10 => sub_stripes == 2,
        block_group::RAID1 => num_stripes == 2,
        block_group::RAID1C3 => num_stripes == 3,
        block_group::RAID1C4 => num_stripes == 4,
        block_group::RAID5 => num_stripes >= 2,
        block_group::RAID6 => num_stripes >= 3,
        block_group::DUP => num_stripes == 2,
        _ => num_stripes == 1,
    }
}

/// `btrfs_check_chunk_valid()`
fn check_chunk(
    chunk: &Chunk,
    logical: u64,
    sectorsize: u32,
    mixed: bool,
) -> std::result::Result<(), String> {
    let length = chunk.length.get();
    let stripe_len = chunk.stripe_len.get();
    let num_stripes = chunk.num_stripes.get();
    let sub_stripes = chunk.sub_stripes.get();
    let flags = chunk.r#type.get();
    let profile = flags & block_group::PROFILE_MASK;
    let sectorsize = u64::from(sectorsize);

    let ncopies = match profile {
        block_group::RAID1C4 => 4,
        block_group::RAID1C3 => 3,
        block_group::RAID1 | block_group::DUP | block_group::RAID10 | block_group::RAID5 => 2,
        block_group::RAID6 => 3,
        _ => 1,
    };
    let nparity = nr_parity(flags);

    if num_stripes == 0 {
        return Err(format!("invalid chunk num_stripes, have {num_stripes}"));
    }
    if usize::from(num_stripes) < ncopies {
        return Err(format!(
            "invalid chunk num_stripes < ncopies, have {num_stripes} < {ncopies}"
        ));
    }
    if nparity != 0 && usize::from(num_stripes) == nparity {
        return Err(format!(
            "invalid chunk num_stripes == nparity, have {num_stripes} == {nparity}"
        ));
    }
    if !logical.is_multiple_of(sectorsize) {
        return Err(format!(
            "invalid chunk logical, have {logical} should aligned to {sectorsize}"
        ));
    }
    if u64::from(chunk.sector_size.get()) != sectorsize {
        return Err(format!(
            "invalid chunk sectorsize, have {} expect {sectorsize}",
            chunk.sector_size.get()
        ));
    }
    if length == 0 || !length.is_multiple_of(sectorsize) {
        return Err(format!("invalid chunk length, have {length}"));
    }
    if logical.checked_add(length).is_none() {
        return Err(format!(
            "invalid chunk logical start and length, have logical start {logical} length {length}"
        ));
    }
    if stripe_len != STRIPE_LEN {
        return Err(format!("invalid chunk stripe length: {stripe_len}"));
    }
    if length >= u64::from(u32::MAX) * STRIPE_LEN {
        return Err(format!("chunk length too large: have {length}"));
    }
    let known = block_group::TYPE_MASK | block_group::PROFILE_MASK;
    if flags & !known != 0 {
        return Err(format!("unrecognized chunk type: 0x{:x}", flags & !known));
    }
    if profile.count_ones() > 1 {
        return Err(format!(
            "invalid chunk profile flag: 0x{profile:x}, expect 0 or 1 bit set"
        ));
    }
    if flags & block_group::TYPE_MASK == 0 {
        return Err(format!(
            "missing chunk type flag, have 0x{flags:x} one bit must be set in 0x{:x}",
            block_group::TYPE_MASK
        ));
    }
    if flags & block_group::SYSTEM != 0 && flags & (block_group::METADATA | block_group::DATA) != 0
    {
        return Err(format!(
            "system chunk with data or metadata type: 0x{flags:x}"
        ));
    }
    if !mixed && flags & block_group::METADATA != 0 && flags & block_group::DATA != 0 {
        return Err(format!("mixed chunk type in non-mixed mode: 0x{flags:x}"));
    }
    if !profile_is_valid(flags, num_stripes, sub_stripes) {
        return Err(format!(
            "invalid num_stripes:sub_stripes {num_stripes}:{sub_stripes} for profile {profile}"
        ));
    }
    Ok(())
}

fn stripe_loc(stripe: &Stripe) -> StripeLoc {
    StripeLoc {
        devid: stripe.devid.get(),
        physical: stripe.offset.get(),
    }
}

/// A chunk from the payload of a chunk item, or of the system chunk array.
pub fn parse_chunk(logical: u64, data: &[u8], sectorsize: u32, mixed: bool) -> Result<ChunkEntry> {
    let too_small = || Error::Corrupt(format!("chunk {logical}: the item is too small"));

    let Ok((chunk, rest)) = Chunk::ref_from_prefix(data) else {
        return Err(too_small());
    };
    if let Err(msg) = check_chunk(chunk, logical, sectorsize, mixed) {
        return Err(Error::Corrupt(format!("chunk {logical}: {msg}")));
    }

    let num_stripes = usize::from(chunk.num_stripes.get());
    let Ok((parsed_stripes, _)) = <[Stripe]>::ref_from_prefix_with_elems(rest, num_stripes) else {
        return Err(too_small());
    };
    let mut stripes = Vec::with_capacity(num_stripes);
    for stripe in parsed_stripes {
        stripes.push(stripe_loc(stripe));
    }

    Ok(ChunkEntry {
        start: logical,
        length: chunk.length.get(),
        flags: chunk.r#type.get(),
        stripe_len: chunk.stripe_len.get(),
        sub_stripes: usize::from(chunk.sub_stripes.get()),
        stripes,
    })
}

/// The chunks in the system chunk array of the superblock, which are needed to
/// read the chunk tree, see `btrfs_read_sys_array()`.
pub fn read_sys_array(sb: &SuperBlock, sectorsize: u32, mixed: bool) -> Result<ChunkMap> {
    let size = sb.sys_chunk_array_size.get() as usize;
    let Some(array) = sb.sys_chunk_array.get(..size) else {
        return Err(Error::Corrupt(format!(
            "sys_array_size {size} shouldn't exceed {} bytes",
            sb.sys_chunk_array.len()
        )));
    };

    let mut map = ChunkMap::default();
    let mut offset = 0;
    while offset < size {
        let Ok((key, _)) = DiskKey::ref_from_prefix(&array[offset..]) else {
            return Err(Error::Corrupt(format!(
                "sys_array too short to read {} bytes at offset {offset}",
                size_of::<DiskKey>()
            )));
        };
        offset += size_of::<DiskKey>();

        if KeyType(key.r#type) != KeyType::CHUNK_ITEM
            || key.objectid.get() != objectid::FIRST_CHUNK_TREE
        {
            return Err(Error::Corrupt(format!(
                "unexpected item type {} in sys_array at offset {offset}",
                key.r#type
            )));
        }

        // At least a chunk with one stripe must be there, the number of
        // stripes tells how much more
        let rest = &array[offset..];
        let Ok((chunk, _)) = Chunk::ref_from_prefix(rest) else {
            return Err(Error::Corrupt(format!(
                "sys_array too short to read {} bytes at offset {offset}",
                chunk_item_size(1)
            )));
        };
        let num_stripes = usize::from(chunk.num_stripes.get());
        if num_stripes == 0 {
            return Err(Error::Corrupt(format!(
                "invalid number of stripes {num_stripes} in sys_array at offset {offset}"
            )));
        }
        let len = chunk_item_size(num_stripes);
        let Some(item) = rest.get(..len) else {
            return Err(Error::Corrupt(format!(
                "sys_array too short to read {len} bytes at offset {offset}"
            )));
        };

        map.insert(parse_chunk(key.offset.get(), item, sectorsize, mixed)?);
        offset += len;
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zerocopy::{FromZeros, IntoBytes};

    const START: u64 = SZ_1M as u64;
    const SUB_STRIPE: u64 = 0x1000_0000;

    /// Stripe `i` is on device `i + 1`, at `(i + 1) * SUB_STRIPE`.
    fn entry(flags: u64, num_stripes: u64, sub_stripes: usize) -> ChunkEntry {
        ChunkEntry {
            start: START,
            length: SZ_1G as u64,
            flags,
            stripe_len: STRIPE_LEN,
            sub_stripes,
            stripes: (0..num_stripes)
                .map(|i| StripeLoc {
                    devid: i + 1,
                    physical: (i + 1) * SUB_STRIPE,
                })
                .collect(),
        }
    }

    fn mapping(devid: u64, physical: u64, len: u64) -> Option<Mapping> {
        Some(Mapping {
            devid,
            physical,
            len,
        })
    }

    #[test]
    fn single_and_mirrored_profiles() {
        let offset = 70000;
        let single = entry(block_group::DATA, 1, 1);
        assert_eq!(
            map_read(&single, START + offset, 0),
            mapping(1, SUB_STRIPE + offset, STRIPE_LEN - (offset - STRIPE_LEN))
        );
        assert_eq!(map_read(&single, START + offset, 1), None);

        let raid1 = entry(block_group::METADATA | block_group::RAID1, 2, 1);
        assert_eq!(num_copies(&raid1), 2);
        assert_eq!(
            map_read(&raid1, START + offset, 1),
            mapping(
                2,
                2 * SUB_STRIPE + offset,
                STRIPE_LEN - (offset - STRIPE_LEN)
            )
        );

        let dup = entry(block_group::SYSTEM | block_group::DUP, 2, 1);
        assert_eq!(map_read(&dup, START + (SZ_4K as u64), 1).unwrap().devid, 2);
        assert_eq!(map_read(&dup, START + (SZ_4K as u64), 2), None);

        // Outside of the chunk
        assert_eq!(map_read(&single, START - 1, 0), None);
        assert_eq!(map_read(&single, START + (SZ_1G as u64), 0), None);
    }

    #[test]
    fn striped_profiles() {
        // The 4th stripe of RAID0 over 3 devices is the 2nd one of device 1
        let raid0 = entry(block_group::DATA | block_group::RAID0, 3, 1);
        assert_eq!(
            map_read(&raid0, START + 3 * STRIPE_LEN + 10, 0),
            mapping(1, SUB_STRIPE + STRIPE_LEN + 10, STRIPE_LEN - 10)
        );
        assert_eq!(
            map_read(&raid0, START + 4 * STRIPE_LEN + 5, 0),
            mapping(2, 2 * SUB_STRIPE + STRIPE_LEN + 5, STRIPE_LEN - 5)
        );

        // The 4th stripe of RAID10 is on the 2nd pair, as the 2nd stripe
        let raid10 = entry(block_group::DATA | block_group::RAID10, 4, 2);
        assert_eq!(
            map_read(&raid10, START + 3 * STRIPE_LEN + 7, 0),
            mapping(3, 3 * SUB_STRIPE + STRIPE_LEN + 7, STRIPE_LEN - 7)
        );
        assert_eq!(
            map_read(&raid10, START + 3 * STRIPE_LEN + 7, 1),
            mapping(4, 4 * SUB_STRIPE + STRIPE_LEN + 7, STRIPE_LEN - 7)
        );
        assert_eq!(map_read(&raid10, START + 7, 2), None);

        // RAID5 over 3 devices has 2 data stripes, and the parity moves on.
        // The 4th data stripe is the 2nd one of the 2nd full stripe, which is
        // rotated by 1.
        let raid5 = entry(block_group::DATA | block_group::RAID5, 3, 1);
        assert_eq!(num_copies(&raid5), 1);
        assert_eq!(
            map_read(&raid5, START + 3 * STRIPE_LEN + 9, 0),
            mapping(3, 3 * SUB_STRIPE + STRIPE_LEN + 9, STRIPE_LEN - 9)
        );
        assert_eq!(map_read(&raid5, START + 9, 1), None);
    }

    fn chunk_bytes(flags: u64, num_stripes: u16, stripe_len: u64) -> Vec<u8> {
        let mut chunk = Chunk::new_zeroed();
        chunk.length = (SZ_8M as u64).into();
        chunk.stripe_len = stripe_len.into();
        chunk.r#type = flags.into();
        chunk.sector_size = (SZ_4K as u32).into();
        chunk.num_stripes = num_stripes.into();
        chunk.sub_stripes = 1.into();

        let mut bytes = chunk.as_bytes().to_vec();
        for _ in 0..num_stripes {
            bytes.extend_from_slice(Stripe::new_zeroed().as_bytes());
        }
        bytes
    }

    #[test]
    fn invalid_chunks_are_refused() {
        const SECTORSIZE: u32 = SZ_4K as u32;
        let ok = chunk_bytes(block_group::DATA, 1, STRIPE_LEN);
        assert_eq!(
            parse_chunk(START, &ok, SECTORSIZE, false)
                .unwrap()
                .stripes
                .len(),
            1
        );

        let bad_stripe_len = chunk_bytes(block_group::DATA, 1, SZ_4K as u64);
        assert!(parse_chunk(START, &bad_stripe_len, SECTORSIZE, false).is_err());

        let raid1_with_one_stripe =
            chunk_bytes(block_group::DATA | block_group::RAID1, 1, STRIPE_LEN);
        assert!(parse_chunk(START, &raid1_with_one_stripe, SECTORSIZE, false).is_err());

        let no_stripes = chunk_bytes(block_group::DATA, 0, STRIPE_LEN);
        assert!(parse_chunk(START, &no_stripes, SECTORSIZE, false).is_err());

        let mixed = chunk_bytes(block_group::DATA | block_group::METADATA, 1, STRIPE_LEN);
        assert!(parse_chunk(START, &mixed, SECTORSIZE, false).is_err());
        assert!(parse_chunk(START, &mixed, SECTORSIZE, true).is_ok());

        let remapped = chunk_bytes(block_group::DATA | block_group::REMAPPED, 1, STRIPE_LEN);
        assert!(parse_chunk(START, &remapped, SECTORSIZE, false).is_err());

        // Unaligned, and the second stripe is cut off
        assert!(parse_chunk(START + 1, &ok, SECTORSIZE, false).is_err());
        let two = chunk_bytes(block_group::DATA | block_group::RAID0, 2, STRIPE_LEN);
        assert!(parse_chunk(START, &two[..two.len() - 1], SECTORSIZE, false).is_err());
    }
}
