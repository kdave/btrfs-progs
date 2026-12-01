//! Finding the root of a tree, see `btrfs_find_last_root()`.

use crate::disk::consts::limits;
use crate::disk::{Key, KeyType, RootItem, LEGACY_ROOT_ITEM_SIZE};
use crate::fs::error::{Error, Result};
use crate::fs::search::{path_item, prev_item, search_slot};
use crate::fs::{Fs, Root};
use zerocopy::{FromZeros, IntoBytes};

/// A root item that is shorter than the current one is a legacy one, the
/// fields it has not are zero.
fn parse_root_item(data: &[u8]) -> Result<RootItem> {
    if data.len() < LEGACY_ROOT_ITEM_SIZE {
        return Err(Error::Corrupt(format!(
            "root item is too small: {} < {LEGACY_ROOT_ITEM_SIZE}",
            data.len()
        )));
    }
    let len = data.len().min(size_of::<RootItem>());
    let mut item = RootItem::new_zeroed();
    item.as_mut_bytes()[..len].copy_from_slice(&data[..len]);
    Ok(item)
}

/// The root of the tree `objectid`, from its newest root item in the root
/// tree. `None` if there is no such tree.
pub fn find_root(fs: &Fs, objectid: u64) -> Result<Option<Root>> {
    let key = Key {
        objectid,
        r#type: KeyType::ROOT_ITEM,
        offset: u64::MAX,
    };
    let (mut path, _) = search_slot(fs, &fs.tree_root, &key)?;
    if !prev_item(fs, &mut path)? {
        return Ok(None);
    }
    let Some((found, data)) = path_item(&path)? else {
        return Ok(None);
    };
    if found.objectid != objectid || found.r#type != KeyType::ROOT_ITEM {
        return Ok(None);
    }

    let item = parse_root_item(data)?;
    if usize::from(item.level) >= limits::MAX_LEVEL {
        return Err(Error::Corrupt(format!(
            "root item of tree {objectid} has a level too big: {}",
            item.level
        )));
    }
    Ok(Some(Root {
        key: found,
        bytenr: item.bytenr.get(),
        level: item.level,
        generation: item.generation.get(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk::DiskKey;
    use crate::fs::testutil::*;

    const ROOT_LEAF: u64 = 0x120000;

    fn root_item(bytenr: u64, level: u8, generation: u64) -> (DiskKey, Vec<u8>) {
        let mut item = RootItem::new_zeroed();
        item.bytenr = bytenr.into();
        item.level = level;
        item.generation = generation.into();
        (
            key(300, KeyType::ROOT_ITEM, generation),
            item.as_bytes().to_vec(),
        )
    }

    #[test]
    fn find_newest_root() {
        let items = [root_item(0x130000, 0, 5), root_item(0x140000, 1, 6)];
        let blocks = [(ROOT_LEAF, leaf(ROOT_LEAF, 6, &items))];
        let device = TestDevice::new("root", &device_image((ROOT_LEAF, 0), &blocks));
        let fs = Fs::open(&device.0).unwrap();

        let root = find_root(&fs, 300).unwrap().unwrap();
        assert_eq!(root.bytenr, 0x140000);
        assert_eq!(root.level, 1);
        assert_eq!(root.generation, 6);
        assert_eq!(root.key.objectid, 300);
        assert_eq!(root.key.offset, 6);
    }

    #[test]
    fn root_not_found() {
        let items = [root_item(0x130000, 0, 5)];
        let blocks = [(ROOT_LEAF, leaf(ROOT_LEAF, 6, &items))];
        let device = TestDevice::new("noroot", &device_image((ROOT_LEAF, 0), &blocks));
        let fs = Fs::open(&device.0).unwrap();

        assert_eq!(find_root(&fs, 400).unwrap(), None);
    }
}
