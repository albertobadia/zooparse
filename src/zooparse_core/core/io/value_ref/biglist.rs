use super::ValueRef;
use crate::core::error::{Result, ZooError};
use crate::core::types::ZooType;
use memmap2;

impl<'a> ValueRef<'a> {
    pub fn biglist_meta(&self) -> Result<(u32, u8, u64, u64)> {
        let tag = self.tag()?;
        if tag != ZooType::BigList {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let bytes = self.reader.bytes();
        let off = self.offset as usize;

        // Check bounds before accessing
        if off + 32 > bytes.len() {
            return Err(ZooError::OffsetOutOfBounds(
                (off + 32) as u64,
                bytes.len() as u64,
            ));
        }

        let page_size = u32::from_le_bytes(
            bytes[off + 8..off + 12]
                .try_into()
                .map_err(|_| ZooError::Io(std::io::Error::other("Invalid page_size bytes")))?,
        );
        let height = bytes[off + 12];
        let length = u64::from_le_bytes(
            bytes[off + 16..off + 24]
                .try_into()
                .map_err(|_| ZooError::Io(std::io::Error::other("Invalid length bytes")))?,
        );
        let tree_root = u64::from_le_bytes(
            bytes[off + 24..off + 32]
                .try_into()
                .map_err(|_| ZooError::Io(std::io::Error::other("Invalid tree_root bytes")))?,
        );
        Ok((page_size, height, length, tree_root))
    }

    pub fn biglist_get(&self, index: u64) -> Result<ValueRef<'a>> {
        let (_, _, length, _) = self.biglist_meta()?;
        if index >= length {
            return Err(ZooError::OutOfBounds(index as usize, length as usize));
        }

        // Only use flat index for the root BigList (offset matches root_offset)
        let root_offset = self.reader.footer().root_offset;
        if self.offset == root_offset
            && let Some(flat_index) = self.reader.flat_index()
            && let Some(offset) = flat_index.get(index)
        {
            return Ok(ValueRef::new(self.reader, offset));
        }

        self.biglist_get_via_tree(index)
    }

    fn biglist_get_via_tree(&self, index: u64) -> Result<ValueRef<'a>> {
        let (page_size, height, length, tree_root_off) = self.biglist_meta()?;
        if index >= length {
            return Err(ZooError::OutOfBounds(index as usize, length as usize));
        }

        let mut curr_off = tree_root_off;
        let mut remaining_idx = index;
        let mut items_per_branch = 1u64;

        // Pre-calculate items_per_branch for the top level with overflow check
        for _ in 0..height {
            items_per_branch = items_per_branch
                .checked_mul(page_size as u64)
                .ok_or_else(|| ZooError::Io(std::io::Error::other("BigList height overflow")))?;
        }

        for _ in (1..=height).rev() {
            let child_idx = remaining_idx / items_per_branch;
            remaining_idx %= items_per_branch;
            items_per_branch /= page_size as u64;

            let next_item_ref_off = curr_off + 16 + (child_idx * 8);
            curr_off = self.read_u64_at(next_item_ref_off)?;
        }

        let leaf_ref = ValueRef::new(self.reader, curr_off);
        let leaf_len = leaf_ref.array_len()?;
        if remaining_idx >= leaf_len as u64 {
            return Err(ZooError::OutOfBounds(remaining_idx as usize, leaf_len));
        }
        let final_off_pos = curr_off + 16 + (remaining_idx * 8);
        let final_item_off = self.read_u64_at(final_off_pos)?;
        Ok(ValueRef::new(self.reader, final_item_off))
    }

    pub fn biglist_iter(&self) -> Result<BigListIter<'a>> {
        let (page_size, height, length, tree_root_off) = self.biglist_meta()?;
        Ok(BigListIter::new(
            self.reader,
            tree_root_off,
            height,
            length,
            page_size,
        ))
    }

    pub fn biglist_warm_up(&self) -> Result<()> {
        let (_, height, _, tree_root_off) = self.biglist_meta()?;
        self.warm_up_node(tree_root_off, height)
    }

    fn warm_up_node(&self, offset: u64, height: u8) -> Result<()> {
        let node_ref = ValueRef::new(self.reader, offset);
        let len = node_ref.array_len()?;

        // Advise the OS that we will need these pages soon.
        // This is much more efficient than manually touching pages.
        let node_size = 16 + (len as u64 * 8);
        self.reader
            .advise(offset, node_size as usize, memmap2::Advice::WillNeed)?;

        if height > 0 {
            for i in 0..len {
                let child_off = node_ref.read_u64_at(offset + 16 + (i as u64 * 8))?;
                self.warm_up_node(child_off, height - 1)?;
            }
        }
        Ok(())
    }
}

pub struct BigListIter<'a> {
    reader: &'a crate::io::reader::ZooReader,
    stack: Vec<(u64, usize, usize)>, // (node_offset, current_index, length)
    height: u8,
    total_length: u64,
    current_count: u64,
}

impl<'a> BigListIter<'a> {
    pub fn new(
        reader: &'a crate::io::reader::ZooReader,
        root_off: u64,
        height: u8,
        total_length: u64,
        _page_size: u32,
    ) -> Self {
        let mut iter = Self {
            reader,
            stack: Vec::with_capacity(height as usize + 1),
            height,
            total_length,
            current_count: 0,
        };

        if total_length > 0 {
            // Initialize stack by going down to the first leaf
            let _ = iter.descend(root_off, height);
        }

        iter
    }

    fn descend(&mut self, mut offset: u64, mut height: u8) -> Result<()> {
        loop {
            let node_ref = ValueRef::new(self.reader, offset);
            let len = node_ref.array_len_unchecked();
            self.stack.push((offset, 0, len));

            if height == 0 {
                break;
            }

            // Get first child
            offset = node_ref.read_u64_at(offset + 16)?;
            height -= 1;
        }
        Ok(())
    }
}

impl<'a> Iterator for BigListIter<'a> {
    type Item = Result<ValueRef<'a>>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.current_count >= self.total_length {
            return None;
        }

        // The top of the stack is always a leaf (height 0)
        let (node_off, idx, len) = self.stack.last_mut()?;
        let item_off_res =
            ValueRef::new(self.reader, *node_off).read_u64_at(*node_off + 16 + (*idx as u64 * 8));

        let item_off = match item_off_res {
            Ok(off) => off,
            Err(e) => return Some(Err(e)),
        };

        *idx += 1;
        self.current_count += 1;

        // If we finished this leaf, backtrack and find next
        if *idx >= *len && self.current_count < self.total_length {
            self.stack.pop();
            while let Some((parent_off, p_idx, p_len)) = self.stack.last_mut() {
                *p_idx += 1;
                if *p_idx < *p_len {
                    // Found a sibling branch, descend into it
                    let parent_node = ValueRef::new(self.reader, *parent_off);
                    let child_off_res =
                        parent_node.read_u64_at(*parent_off + 16 + (*p_idx as u64 * 8));
                    match child_off_res {
                        Ok(child_off) => {
                            let current_height = self.height - (self.stack.len() as u8 - 1);
                            if let Err(e) = self.descend(child_off, current_height - 1) {
                                return Some(Err(e));
                            }
                            break;
                        }
                        Err(e) => return Some(Err(e)),
                    }
                } else {
                    self.stack.pop();
                }
            }
        }

        Some(Ok(ValueRef::new(self.reader, item_off)))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = (self.total_length - self.current_count) as usize;
        (remaining, Some(remaining))
    }
}
