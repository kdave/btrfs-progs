//! Searching a tree, see `btrfs_search_slot()` and `btrfs_next_item()`.

use crate::disk::block::{self, item_data, View};
use crate::disk::Key;
use crate::fs::error::{Error, Result};
use crate::fs::tree_block::{read_tree_block, Check};
use crate::fs::{Fs, Root};

/// A block of the path, and the slot taken in it.
pub struct PathEntry {
    pub bytenr: u64,
    pub buf: Vec<u8>,
    pub slot: usize,
}

/// The blocks from a leaf up to the root node, `levels[0]` is the leaf. It
/// owns the blocks, so it stays valid until it is dropped.
pub struct Path {
    pub levels: Vec<PathEntry>,
}

fn view(entry: &PathEntry) -> Result<View<'_>> {
    match block::parse_block(&entry.buf) {
        Ok(v) => Ok(v),
        Err(e) => Err(Error::Corrupt(format!(
            "bad tree block {}, {e}",
            entry.bytenr
        ))),
    }
}

fn nritems(entry: &PathEntry) -> Result<usize> {
    Ok(match view(entry)? {
        View::Node { ptrs, .. } => ptrs.len(),
        View::Leaf { items, .. } => items.len(),
    })
}

/// Find `key` in the tree with the root `root`. This is the read only
/// part of `btrfs_search_slot()`.
///
/// Returns the path to the leaf, and if the key was found. If not, the slot is
/// where the key would be inserted: the first item that is larger, which is
/// past the last item of the leaf if there is none in the leaf.
pub fn search_slot(fs: &Fs, root: &Root, key: &Key) -> Result<(Path, bool)> {
    let mut levels = Vec::new();
    let mut bytenr = root.bytenr;
    let mut check = Check {
        level: Some(root.level),
        generation: Some(root.generation),
    };

    loop {
        let buf = read_tree_block(fs, bytenr, &check)?;
        let entry = PathEntry {
            bytenr,
            buf,
            slot: 0,
        };

        let slot: usize;
        let exact: bool;
        let child: Option<(u64, Check)>;

        match view(&entry)? {
            View::Node { header, ptrs } => {
                slot = match ptrs.binary_search_by(|ptr| Key::from(&ptr.key).cmp(key)) {
                    Ok(slot) => slot,
                    Err(slot) if slot > 0 => slot - 1,
                    Err(_) => 0,
                };
                let Some(ptr) = ptrs.get(slot) else {
                    return Err(Error::Corrupt(format!(
                        "bad tree block {bytenr}, the node is empty"
                    )));
                };
                exact = false;
                child = Some((
                    ptr.blockptr.get(),
                    Check {
                        level: Some(header.level - 1),
                        generation: Some(ptr.generation.get()),
                    },
                ));
            }
            View::Leaf { items, .. } => {
                match items.binary_search_by(|item| Key::from(&item.key).cmp(key)) {
                    Ok(s) => {
                        slot = s;
                        exact = true;
                    }
                    Err(s) => {
                        slot = s;
                        exact = false;
                    }
                }
                child = None;
            }
        }

        levels.push(PathEntry { slot, ..entry });
        match child {
            Some((child_bytenr, child_check)) => {
                bytenr = child_bytenr;
                check = child_check;
            }
            None => {
                levels.reverse();
                return Ok((Path { levels }, exact));
            }
        }
    }
}

/// The item that the path points at, `None` if the slot is past the last item
/// of the leaf. The data is in the path.
pub fn path_item(path: &Path) -> Result<Option<(Key, &[u8])>> {
    let entry = &path.levels[0];
    let View::Leaf { items, data, .. } = view(entry)? else {
        return Err(Error::Corrupt(format!(
            "bad tree block {}, the path does not end in a leaf",
            entry.bytenr
        )));
    };
    let Some(item) = items.get(entry.slot) else {
        return Ok(None);
    };
    let data = match item_data(data, item) {
        Ok(d) => d,
        Err(e) => {
            return Err(Error::Corrupt(format!(
                "bad tree block {}, {e}",
                entry.bytenr
            )))
        }
    };
    Ok(Some((Key::from(&item.key), data)))
}

fn read_child(fs: &Fs, path: &mut Path, level: usize, last_slot: bool) -> Result<()> {
    let parent = &path.levels[level];
    let bytenr: u64;
    let check: Check;
    match view(parent)? {
        View::Node { header, ptrs } => {
            let Some(ptr) = ptrs.get(parent.slot) else {
                return Err(Error::Corrupt(format!(
                    "bad node block {}, slot {} >= nritems {}",
                    parent.bytenr,
                    parent.slot,
                    ptrs.len()
                )));
            };
            bytenr = ptr.blockptr.get();
            check = Check {
                level: Some(header.level - 1),
                generation: Some(ptr.generation.get()),
            };
        }
        View::Leaf { .. } => unreachable!(),
    }

    let buf = read_tree_block(fs, bytenr, &check)?;
    path.levels[level - 1] = PathEntry {
        bytenr,
        buf,
        slot: 0,
    };

    // The slot of the child, the first one or the last one
    let child = &mut path.levels[level - 1];
    let count = nritems(child)?;
    if last_slot {
        child.slot = if level > 1 {
            count.saturating_sub(1)
        } else {
            count
        };
    }
    Ok(())
}

/// Go to the first item of the next leaf. `false` if there is none.
fn next_leaf(fs: &Fs, path: &mut Path) -> Result<bool> {
    // Up to the first node that has a pointer after the one taken
    let mut level = 1;
    while level < path.levels.len() {
        if path.levels[level].slot + 1 < nritems(&path.levels[level])? {
            path.levels[level].slot += 1;
            break;
        }
        level += 1;
    }
    if level == path.levels.len() {
        return Ok(false);
    }

    // And down along the first pointers
    while level > 0 {
        read_child(fs, path, level, false)?;
        level -= 1;
    }
    Ok(true)
}

/// Go to the last item of the previous leaf, with the slot past the last item
/// of it. `false` if there is none.
fn prev_leaf(fs: &Fs, path: &mut Path) -> Result<bool> {
    let mut level = 1;
    while level < path.levels.len() {
        if path.levels[level].slot > 0 {
            path.levels[level].slot -= 1;
            break;
        }
        level += 1;
    }
    if level == path.levels.len() {
        return Ok(false);
    }

    while level > 0 {
        read_child(fs, path, level, true)?;
        level -= 1;
    }
    Ok(true)
}

/// Go to the next item, maybe in the next leaf, like `btrfs_next_item()`.
/// `false` if there is no more item.
pub fn next_item(fs: &Fs, path: &mut Path) -> Result<bool> {
    path.levels[0].slot += 1;
    // A leaf may have no items
    while path.levels[0].slot >= nritems(&path.levels[0])? {
        if !next_leaf(fs, path)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Go to the previous item, maybe in the previous leaf. `false` if there is no
/// more item before it.
pub fn prev_item(fs: &Fs, path: &mut Path) -> Result<bool> {
    loop {
        let slot = path.levels[0].slot.min(nritems(&path.levels[0])?);
        if slot > 0 {
            path.levels[0].slot = slot - 1;
            return Ok(true);
        }
        if !prev_leaf(fs, path)? {
            return Ok(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk::{DiskKey, KeyType};
    use crate::fs::testutil::*;

    const NODE: u64 = 0x130000;
    const LEAF1: u64 = 0x140000;
    const LEAF2: u64 = 0x150000;

    fn search_key(offset: u64) -> Key {
        Key {
            objectid: 300,
            r#type: KeyType::INODE_ITEM,
            offset,
        }
    }

    fn item(offset: u64) -> (DiskKey, Vec<u8>) {
        (key(300, KeyType::INODE_ITEM, offset), vec![offset as u8; 8])
    }

    /// A tree of two levels: a node, and the leaves with the offsets 10 and
    /// 20, and 30 and 40.
    fn open_tree(name: &str, leaf2: Vec<u8>) -> (TestDevice, Fs, Root) {
        let blocks = [
            (
                NODE,
                node(
                    NODE,
                    1,
                    6,
                    &[
                        (key(300, KeyType::INODE_ITEM, 10), LEAF1, 6),
                        (key(300, KeyType::INODE_ITEM, 30), LEAF2, 6),
                    ],
                ),
            ),
            (LEAF1, leaf(LEAF1, 6, &[item(10), item(20)])),
            (LEAF2, leaf2),
        ];
        let device = TestDevice::new(name, &device_image((0x120000, 0), &blocks));
        let fs = Fs::open(&device.0).unwrap();
        let root = Root {
            key: Key {
                objectid: 300,
                r#type: KeyType::ROOT_ITEM,
                offset: 0,
            },
            bytenr: NODE,
            level: 1,
            generation: 6,
        };
        (device, fs, root)
    }

    fn good_leaf2() -> Vec<u8> {
        leaf(LEAF2, 6, &[item(30), item(40)])
    }

    /// The offset of the key that the path points at
    fn offset_at(path: &Path) -> Option<u64> {
        path_item(path).unwrap().map(|(key, _)| key.offset)
    }

    #[test]
    fn exact_match_and_insertion_points() {
        let (_device, fs, root) = open_tree("search", good_leaf2());

        // First item, exact
        let (path, exact) = search_slot(&fs, &root, &search_key(10)).unwrap();
        assert!(exact);
        assert_eq!(offset_at(&path), Some(10));

        // Between two items of a leaf
        let (path, exact) = search_slot(&fs, &root, &search_key(15)).unwrap();
        assert!(!exact);
        assert_eq!(offset_at(&path), Some(20));

        // The last item of the first leaf
        let (path, exact) = search_slot(&fs, &root, &search_key(20)).unwrap();
        assert!(exact);
        assert_eq!(offset_at(&path), Some(20));

        // Between leaves
        let (path, exact) = search_slot(&fs, &root, &search_key(25)).unwrap();
        assert!(!exact);
        assert_eq!(path.levels[0].bytenr, LEAF1);
        assert_eq!(offset_at(&path), None);

        // First item of the second leaf
        let (path, exact) = search_slot(&fs, &root, &search_key(30)).unwrap();
        assert!(exact);
        assert_eq!(offset_at(&path), Some(30));

        // Past the last item of the tree
        let (path, exact) = search_slot(&fs, &root, &search_key(45)).unwrap();
        assert!(!exact);
        assert_eq!(path.levels[0].bytenr, LEAF2);
        assert_eq!(offset_at(&path), None);
    }

    #[test]
    fn item_iteration() {
        let (_device, fs, root) = open_tree("iterate", good_leaf2());

        // Iterate forward from the first item
        let (mut path, exact) = search_slot(&fs, &root, &search_key(10)).unwrap();
        assert!(exact);
        assert_eq!(offset_at(&path), Some(10));

        assert!(next_item(&fs, &mut path).unwrap());
        assert_eq!(offset_at(&path), Some(20));

        assert!(next_item(&fs, &mut path).unwrap());
        assert_eq!(offset_at(&path), Some(30));

        assert!(next_item(&fs, &mut path).unwrap());
        assert_eq!(offset_at(&path), Some(40));

        assert!(!next_item(&fs, &mut path).unwrap());

        // Iterate backwards from the insertion point past the last item
        let (mut path, exact) = search_slot(&fs, &root, &search_key(50)).unwrap();
        assert!(!exact);
        assert_eq!(offset_at(&path), None);

        assert!(prev_item(&fs, &mut path).unwrap());
        assert_eq!(offset_at(&path), Some(40));

        assert!(prev_item(&fs, &mut path).unwrap());
        assert_eq!(offset_at(&path), Some(30));

        assert!(prev_item(&fs, &mut path).unwrap());
        assert_eq!(offset_at(&path), Some(20));

        assert!(prev_item(&fs, &mut path).unwrap());
        assert_eq!(offset_at(&path), Some(10));

        assert!(!prev_item(&fs, &mut path).unwrap());
    }

    #[test]
    fn iteration_crosses_empty_leaves() {
        let (_device, fs, root) = open_tree("empty_leaf", leaf(LEAF2, 6, &[]));
        let (mut path, _) = search_slot(&fs, &root, &search_key(20)).unwrap();
        assert_eq!(offset_at(&path), Some(20));
        assert!(!next_item(&fs, &mut path).unwrap());
    }
}
