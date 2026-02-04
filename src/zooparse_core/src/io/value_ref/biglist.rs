use super::ValueRef;
use crate::error::{Result, ZooError};
use crate::types::ZooType;

impl<'a> ValueRef<'a> {
    pub fn biglist_meta(&self) -> Result<(u32, u8, u64, u64)> {
        let tag = self.tag()?;
        if tag != ZooType::BigList {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let bytes = self.reader.bytes();
        let off = self.offset as usize;
        let page_size = u32::from_le_bytes(bytes[off + 8..off + 12].try_into().unwrap());
        let height = bytes[off + 12];
        let length = u64::from_le_bytes(bytes[off + 16..off + 24].try_into().unwrap());
        let tree_root = u64::from_le_bytes(bytes[off + 24..off + 32].try_into().unwrap());
        Ok((page_size, height, length, tree_root))
    }

    pub fn biglist_get(&self, index: u64) -> Result<ValueRef<'a>> {
        let (page_size, height, length, tree_root_off) = self.biglist_meta()?;
        if index >= length {
            return Err(ZooError::OutOfBounds(index as usize, length as usize));
        }

        let mut curr_off = tree_root_off;
        let mut remaining_idx = index;
        let mut items_per_branch = 1u64;

        // Pre-calculate items_per_branch for the top level
        for _ in 0..height {
            items_per_branch *= page_size as u64;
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
}
