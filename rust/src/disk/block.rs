//! The layout of a tree block: a node or a leaf.

use std::fmt;

use zerocopy::FromBytes;

use crate::disk::{Header, Item, KeyPtr};

/// A tree block split into its parts, borrowing the bytes of the block.
pub enum View<'a> {
    Node {
        header: &'a Header,
        ptrs: &'a [KeyPtr],
    },
    Leaf {
        header: &'a Header,
        items: &'a [Item],
        /// Everything after the header, the `offset` of an item is relative to
        /// its start.
        data: &'a [u8],
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockError {
    /// Shorter than a header
    TooShort,
    /// `nritems` is more than the block can hold
    TooManyItems,
    /// The data of an item is not inside the block
    ItemOutOfRange,
}

impl fmt::Display for BlockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            BlockError::TooShort => "block is shorter than a header",
            BlockError::TooManyItems => "nritems does not fit in the block",
            BlockError::ItemOutOfRange => "item data is out of the block",
        })
    }
}

impl std::error::Error for BlockError {}

/// Split the bytes of a tree block. Only the sizes are checked: the checksum
/// and the header fields are for the caller.
pub fn parse_block(buf: &[u8]) -> Result<View<'_>, BlockError> {
    let Ok((header, body)) = Header::ref_from_prefix(buf) else {
        return Err(BlockError::TooShort);
    };
    let nritems = header.nritems.get() as usize;

    if header.level == 0 {
        let Ok((items, _)) = <[Item]>::ref_from_prefix_with_elems(body, nritems) else {
            return Err(BlockError::TooManyItems);
        };
        Ok(View::Leaf {
            header,
            items,
            data: body,
        })
    } else {
        let Ok((ptrs, _)) = <[KeyPtr]>::ref_from_prefix_with_elems(body, nritems) else {
            return Err(BlockError::TooManyItems);
        };
        Ok(View::Node { header, ptrs })
    }
}

pub fn header<'a>(view: &View<'a>) -> &'a Header {
    match view {
        View::Node { header, .. } | View::Leaf { header, .. } => header,
    }
}

/// The data of a leaf item, `data` is the one of the `View`.
pub fn item_data<'a>(data: &'a [u8], item: &Item) -> Result<&'a [u8], BlockError> {
    let start = item.offset.get() as usize;
    let Some(end) = start.checked_add(item.size.get() as usize) else {
        return Err(BlockError::ItemOutOfRange);
    };
    let Some(item_data) = data.get(start..end) else {
        return Err(BlockError::ItemOutOfRange);
    };
    Ok(item_data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sizes::*;
    use zerocopy::{FromZeros, IntoBytes};

    const HEADER_SIZE: usize = size_of::<Header>();

    fn block(level: u8, nritems: u32) -> Vec<u8> {
        let mut header = Header::new_zeroed();
        header.level = level;
        header.nritems = nritems.into();

        let mut buf = vec![0u8; SZ_4K];
        buf[..HEADER_SIZE].copy_from_slice(header.as_bytes());
        buf
    }

    #[test]
    fn leaf_and_node() {
        let buf = block(0, 3);
        let View::Leaf { items, .. } = parse_block(&buf).unwrap() else {
            panic!("not a leaf");
        };
        assert_eq!(items.len(), 3);

        let buf = block(1, 5);
        let View::Node { ptrs, .. } = parse_block(&buf).unwrap() else {
            panic!("not a node");
        };
        assert_eq!(ptrs.len(), 5);
    }

    #[test]
    fn too_short_or_too_many_items() {
        assert_eq!(parse_block(&[0; 50]).err(), Some(BlockError::TooShort));
        assert_eq!(
            parse_block(&block(0, u32::MAX)).err(),
            Some(BlockError::TooManyItems)
        );
        assert_eq!(
            parse_block(&block(2, 1000)).err(),
            Some(BlockError::TooManyItems)
        );
    }

    #[test]
    fn item_data_must_be_inside_the_block() {
        let mut buf = block(0, 1);
        let mut item = Item::new_zeroed();
        item.offset = 100.into();
        item.size = 20.into();
        buf[HEADER_SIZE..HEADER_SIZE + size_of::<Item>()].copy_from_slice(item.as_bytes());

        let View::Leaf { items, data, .. } = parse_block(&buf).unwrap() else {
            panic!("not a leaf");
        };
        assert_eq!(item_data(data, &items[0]).unwrap().len(), 20);

        let mut bad = Item::new_zeroed();
        bad.offset = u32::MAX.into();
        bad.size = u32::MAX.into();
        assert_eq!(item_data(data, &bad), Err(BlockError::ItemOutOfRange));
    }
}
