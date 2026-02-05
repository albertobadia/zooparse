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

            let parent_off = curr_off;

            // Check cache first
            let shard_idx = ((parent_off ^ child_idx) as usize) % 16;
            let cached_child_off = {
                let cache = self.reader.node_cache[shard_idx].lock().unwrap();
                cache.get(&(parent_off, child_idx))
            };

            if let Some(child_off) = cached_child_off {
                curr_off = child_off;
            } else {
                let next_item_ref_off = parent_off + 16 + (child_idx * 8);

                // Prefetch logic...
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    use core::arch::x86_64::{_MM_HINT_T0, _mm_prefetch};
                    _mm_prefetch(
                        self.reader.bytes().as_ptr().add(next_item_ref_off as usize) as *const i8,
                        _MM_HINT_T0,
                    );
                }
                #[cfg(target_arch = "aarch64")]
                unsafe {
                    core::arch::asm!(
                        "prfm pldl1keep, [{}]",
                        in(reg) self.reader.bytes().as_ptr().add(next_item_ref_off as usize),
                        options(readonly, nostack, preserves_flags)
                    );
                }

                curr_off = self.read_u64_at(next_item_ref_off)?;

                // Prefetch logic...
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    use core::arch::x86_64::{_MM_HINT_T0, _mm_prefetch};
                    _mm_prefetch(
                        self.reader.bytes().as_ptr().add(curr_off as usize) as *const i8,
                        _MM_HINT_T0,
                    );
                }
                #[cfg(target_arch = "aarch64")]
                unsafe {
                    core::arch::asm!(
                        "prfm pldl1keep, [{}]",
                        in(reg) self.reader.bytes().as_ptr().add(curr_off as usize),
                        options(readonly, nostack, preserves_flags)
                    );
                }

                // Update cache
                let mut cache = self.reader.node_cache[shard_idx].lock().unwrap();
                cache.put((parent_off, child_idx), curr_off);
            }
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

    pub fn biglist_warm_up(&self) -> Result<()> {
        let (_, height, _, tree_root_off) = self.biglist_meta()?;
        self.warm_up_node(tree_root_off, height)
    }

    fn warm_up_node(&self, offset: u64, height: u8) -> Result<()> {
        let node_ref = ValueRef::new(self.reader, offset);
        let len = node_ref.array_len()?;

        // "Touch" the node bytes to bring them into Page Cache.
        let node_size = 16 + (len as u64 * 8);
        let bytes = self.reader.bytes();
        let mut _sum = 0u8;
        for i in (0..node_size).step_by(4096) {
            _sum ^= bytes[(offset + i) as usize];
        }
        // Touch last byte too
        _sum ^= bytes[(offset + node_size - 1) as usize];

        if height > 0 {
            for i in 0..len {
                let child_off = node_ref.read_u64_at(offset + 16 + (i as u64 * 8))?;
                self.warm_up_node(child_off, height - 1)?;
            }
        }
        Ok(())
    }
}
