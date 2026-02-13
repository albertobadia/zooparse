use super::ValueRef;
use crate::core::constants::MAX_ALLOCATION_SIZE;
use crate::core::error::{Result, ZooError};
use crate::core::types::ZooType;

impl<'a> ValueRef<'a> {
    pub fn array_len(&self) -> Result<usize> {
        let tag = self.tag()?;
        if tag != ZooType::Array {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        Ok(self.array_len_unchecked())
    }

    pub(crate) fn array_len_unchecked(&self) -> usize {
        self.read_u64_at(self.offset + 8).unwrap_or(0) as usize
    }

    pub fn array_get(&self, index: usize) -> Result<ValueRef<'a>> {
        let len = self.array_len()?;
        if index >= len {
            return Err(ZooError::OutOfBounds(index, len));
        }
        let off = self.offset + 16 + (index as u64 * 8);

        // Prefetch next item offset
        if index + 1 < len {
            crate::io::prefetch_read(unsafe {
                self.reader.bytes().as_ptr().add((off + 8) as usize)
            });
        }

        let item_off = self.read_u64_at(off)?;
        Ok(ValueRef::new(self.reader, item_off))
    }

    pub fn object_len(&self) -> Result<usize> {
        let tag = self.tag()?;
        if tag != ZooType::Object {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        Ok(self.object_len_unchecked())
    }

    pub(crate) fn object_len_unchecked(&self) -> usize {
        self.read_u64_at(self.offset + 8).unwrap_or(0) as usize
    }

    pub fn object_get(&self, key: &str) -> Result<Option<ValueRef<'a>>> {
        let len = self.object_len()?;
        if len == 0 {
            return Ok(None);
        }

        let entries_start = self.offset + 16;
        let mut left = 0;
        let mut right = len;

        while left < right {
            let mid = left + (right - left) / 2;
            let entry_off = entries_start + (mid as u64 * 16);

            // Prefetch the mid entry (key offset and value offset)
            crate::io::prefetch_read(unsafe {
                self.reader.bytes().as_ptr().add(entry_off as usize)
            });

            let key_off = self.read_u64_at(entry_off)?;
            let key_ref = ValueRef::new(self.reader, key_off);
            let stored_key = key_ref.as_str_unchecked()?;

            match stored_key.cmp(key) {
                std::cmp::Ordering::Equal => {
                    let val_off = self.read_u64_at(entry_off + 8)?;
                    return Ok(Some(ValueRef::new(self.reader, val_off)));
                }
                std::cmp::Ordering::Less => left = mid + 1,
                std::cmp::Ordering::Greater => right = mid,
            }
        }
        Ok(None)
    }

    pub fn object_get_entry_at(&self, index: usize) -> Result<(&'a str, ValueRef<'a>)> {
        let len = self.object_len()?;
        if index >= len {
            return Err(ZooError::OutOfBounds(index, len));
        }

        let entries_start = self.offset + 16;
        let entry_off = entries_start + (index as u64 * 16);

        // Prefetch next entry
        if index + 1 < len {
            crate::io::prefetch_read(unsafe {
                self.reader.bytes().as_ptr().add((entry_off + 16) as usize)
            });
        }

        let key_off = self.read_u64_at(entry_off)?;
        let key_ref = ValueRef::new(self.reader, key_off);
        let key = key_ref.as_str()?;

        let val_off = self.read_u64_at(entry_off + 8)?;
        let val_ref = ValueRef::new(self.reader, val_off);

        Ok((key, val_ref))
    }

    pub fn object_keys(&self) -> Result<Vec<&'a str>> {
        let len = self.object_len()?;
        let alloc_size = len * std::mem::size_of::<&str>();
        if alloc_size > MAX_ALLOCATION_SIZE {
            return Err(ZooError::AllocationLimitExceeded(
                alloc_size,
                MAX_ALLOCATION_SIZE,
            ));
        }
        let mut keys = Vec::with_capacity(len);
        let start = self.offset + 16;
        for i in 0..len {
            let key_off = self.read_u64_at(start + (i as u64 * 16))?;
            keys.push(ValueRef::new(self.reader, key_off).as_str()?);
        }
        Ok(keys)
    }

    pub fn object_iter(&self) -> Result<Vec<(&'a str, ValueRef<'a>)>> {
        let len = self.object_len()?;
        let mut entries = Vec::with_capacity(len);
        let start = self.offset + 16;
        for i in 0..len {
            let entry_off = start + (i as u64 * 16);
            let k_off = self.read_u64_at(entry_off)?;
            let v_off = self.read_u64_at(entry_off + 8)?;
            let key = ValueRef::new(self.reader, k_off).as_str()?;
            let val = ValueRef::new(self.reader, v_off);
            entries.push((key, val));
        }
        Ok(entries)
    }

    pub fn array_iter_lazy(&self) -> Result<ArrayIter<'a>> {
        let len = self.array_len()?;
        Ok(ArrayIter {
            reader: self.reader,
            base_offset: self.offset + 16,
            index: 0,
            len,
        })
    }

    pub fn object_iter_lazy(&self) -> Result<ObjectIter<'a>> {
        let len = self.object_len()?;
        Ok(ObjectIter {
            value_ref: *self,
            index: 0,
            len,
        })
    }
}

pub struct ArrayIter<'a> {
    reader: &'a crate::io::reader::ZooReader,
    base_offset: u64,
    index: usize,
    len: usize,
}

impl<'a> Iterator for ArrayIter<'a> {
    type Item = Result<ValueRef<'a>>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.len {
            return None;
        }

        let off = self.base_offset + (self.index as u64 * 8);

        // Prefetch next item offset
        if self.index + 1 < self.len {
            crate::io::prefetch_read(unsafe {
                self.reader.bytes().as_ptr().add((off + 8) as usize)
            });
        }

        let item_off_res = ValueRef::new(self.reader, off).read_u64_at(off);
        let res = item_off_res.map(|off| ValueRef::new(self.reader, off));

        self.index += 1;
        Some(res)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.len - self.index;
        (remaining, Some(remaining))
    }
}

impl<'a> ExactSizeIterator for ArrayIter<'a> {}

pub struct ObjectIter<'a> {
    value_ref: ValueRef<'a>,
    index: usize,
    len: usize,
}

impl<'a> Iterator for ObjectIter<'a> {
    type Item = Result<(&'a str, ValueRef<'a>)>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.len {
            return None;
        }
        let res = self.value_ref.object_get_entry_at(self.index);
        self.index += 1;
        Some(res)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.len - self.index;
        (remaining, Some(remaining))
    }
}

impl<'a> ExactSizeIterator for ObjectIter<'a> {}
