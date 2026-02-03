use std::fs::File;
use std::path::Path;

use memmap2::Mmap;

use crate::constants::{FOOTER_SIZE, HEADER_SIZE, MAX_ALLOCATION_SIZE, MAX_NESTING_DEPTH};
use crate::error::{Result, ZooError};
use crate::types::{FileFooter, FileHeader, ZooType, ZooValue};

pub struct ZooReader {
    file: File,
    mmap: Mmap,
    header: FileHeader,
    footer: FileFooter,
    footer_offset: u64,
}

impl ZooReader {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let file = File::open(path)?;
        let mmap = unsafe { Mmap::map(&file)? };

        if mmap.len() < HEADER_SIZE + FOOTER_SIZE {
            return Err(ZooError::FileTooSmall);
        }

        let header_bytes: &[u8; HEADER_SIZE] = mmap[0..HEADER_SIZE].try_into().unwrap();
        let header = FileHeader::from_bytes(header_bytes)?;

        let (footer, footer_offset) = Self::find_valid_footer(&mmap)?;

        Ok(Self {
            file,
            mmap,
            header,
            footer,
            footer_offset,
        })
    }

    fn find_valid_footer(mmap: &Mmap) -> Result<(FileFooter, u64)> {
        let file_size = mmap.len() as u64;
        let mut offset = file_size - FOOTER_SIZE as u64;

        loop {
            if offset < HEADER_SIZE as u64 {
                return Err(ZooError::NoValidFooter);
            }

            let footer_bytes: &[u8; FOOTER_SIZE] = mmap
                [offset as usize..(offset + FOOTER_SIZE as u64) as usize]
                .try_into()
                .unwrap();

            match FileFooter::from_bytes(footer_bytes) {
                Ok(footer) => return Ok((footer, offset)),
                Err(_) => {
                    if offset < FOOTER_SIZE as u64 {
                        return Err(ZooError::NoValidFooter);
                    }
                    offset -= FOOTER_SIZE as u64;
                }
            }
        }
    }

    pub fn header(&self) -> &FileHeader {
        &self.header
    }

    pub fn footer(&self) -> &FileFooter {
        &self.footer
    }

    pub fn transaction_id(&self) -> u64 {
        self.footer.transaction_id
    }

    pub fn root(&self) -> ValueRef<'_> {
        ValueRef::new(self, self.footer.root_offset)
    }

    pub fn refresh(&mut self) -> Result<bool> {
        let old_tx = self.footer.transaction_id;

        // Re-read file size from disk
        let current_file_size = self.file.metadata()?.len();

        // If file grew, recreate mapping
        if current_file_size > self.mmap.len() as u64 {
            self.mmap = unsafe { Mmap::map(&self.file)? };
        }

        let (footer, footer_offset) = Self::find_valid_footer(&self.mmap)?;

        if footer.transaction_id > old_tx {
            self.footer = footer;
            self.footer_offset = footer_offset;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn has_trailing_garbage(&self) -> bool {
        let expected_size = self.footer_offset + FOOTER_SIZE as u64;
        self.mmap.len() as u64 != expected_size
    }

    fn bytes(&self) -> &[u8] {
        &self.mmap
    }

    pub(crate) fn get_byte(&self, offset: usize) -> Result<u8> {
        if offset >= self.mmap.len() {
            return Err(ZooError::OutOfBounds(offset, self.mmap.len()));
        }
        Ok(self.mmap[offset])
    }
}

#[derive(Clone, Copy)]
pub struct ValueRef<'a> {
    reader: &'a ZooReader,
    offset: u64,
}

impl<'a> ValueRef<'a> {
    pub fn new(reader: &'a ZooReader, offset: u64) -> Self {
        Self { reader, offset }
    }

    pub fn offset(&self) -> u64 {
        self.offset
    }

    pub fn tag(&self) -> Result<ZooType> {
        let bytes = self.reader.bytes();
        let off = self.offset as usize;
        if off >= bytes.len() {
            return Err(ZooError::OffsetOutOfBounds(self.offset, bytes.len() as u64));
        }
        ZooType::from_u8(bytes[off]).ok_or(ZooError::InvalidTag(bytes[off]))
    }

    fn read_u64_at(&self, offset: u64) -> Result<u64> {
        let bytes = self.reader.bytes();
        let off = offset as usize;
        if off + 8 > bytes.len() {
            return Err(ZooError::OffsetOutOfBounds(offset, bytes.len() as u64));
        }
        Ok(u64::from_le_bytes(bytes[off..off + 8].try_into().unwrap()))
    }

    pub fn as_null(&self) -> Result<()> {
        let tag = self.tag()?;
        if tag != ZooType::Null {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        Ok(())
    }

    pub fn as_bool(&self) -> Result<bool> {
        let tag = self.tag()?;
        if tag != ZooType::Bool {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let off = self.offset as usize + 7;
        self.reader.get_byte(off).map(|b| b != 0)
    }

    pub fn as_u8(&self) -> Result<u8> {
        let tag = self.tag()?;
        if tag != ZooType::U8 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        self.reader.get_byte(self.offset as usize + 7)
    }

    pub fn as_i8(&self) -> Result<i8> {
        let tag = self.tag()?;
        if tag != ZooType::I8 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        Ok(self.reader.get_byte(self.offset as usize + 7)? as i8)
    }

    pub fn as_u16(&self) -> Result<u16> {
        let tag = self.tag()?;
        if tag != ZooType::U16 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let off = self.offset as usize + 6;
        let bytes = self.reader.bytes();
        if off + 2 > bytes.len() {
            return Err(ZooError::OutOfBounds(off + 2, bytes.len()));
        }
        Ok(u16::from_le_bytes(bytes[off..off + 2].try_into().unwrap()))
    }

    pub fn as_i16(&self) -> Result<i16> {
        let tag = self.tag()?;
        if tag != ZooType::I16 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let off = self.offset as usize + 6;
        let bytes = self.reader.bytes();
        if off + 2 > bytes.len() {
            return Err(ZooError::OutOfBounds(off + 2, bytes.len()));
        }
        Ok(i16::from_le_bytes(bytes[off..off + 2].try_into().unwrap()))
    }

    pub fn as_u32(&self) -> Result<u32> {
        let tag = self.tag()?;
        if tag != ZooType::U32 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let off = self.offset as usize + 4;
        let bytes = self.reader.bytes();
        if off + 4 > bytes.len() {
            return Err(ZooError::OutOfBounds(off + 4, bytes.len()));
        }
        Ok(u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap()))
    }

    pub fn as_i32(&self) -> Result<i32> {
        let tag = self.tag()?;
        if tag != ZooType::I32 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let off = self.offset as usize + 4;
        let bytes = self.reader.bytes();
        if off + 4 > bytes.len() {
            return Err(ZooError::OutOfBounds(off + 4, bytes.len()));
        }
        Ok(i32::from_le_bytes(bytes[off..off + 4].try_into().unwrap()))
    }

    pub fn as_u64(&self) -> Result<u64> {
        let tag = self.tag()?;
        if tag != ZooType::U64 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        self.read_u64_at(self.offset + 8)
    }

    pub fn as_i64(&self) -> Result<i64> {
        let tag = self.tag()?;
        if tag != ZooType::I64 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        Ok(self.read_u64_at(self.offset + 8)? as i64)
    }

    pub fn as_f32(&self) -> Result<f32> {
        let tag = self.tag()?;
        if tag != ZooType::F32 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let off = self.offset as usize + 4;
        let bytes = self.reader.bytes();
        if off + 4 > bytes.len() {
            return Err(ZooError::OutOfBounds(off + 4, bytes.len()));
        }
        Ok(f32::from_le_bytes(bytes[off..off + 4].try_into().unwrap()))
    }

    pub fn as_f64(&self) -> Result<f64> {
        let tag = self.tag()?;
        if tag != ZooType::F64 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let off = self.offset as usize + 8;
        let bytes = self.reader.bytes();
        if off + 8 > bytes.len() {
            return Err(ZooError::OutOfBounds(off + 8, bytes.len()));
        }
        Ok(f64::from_le_bytes(bytes[off..off + 8].try_into().unwrap()))
    }

    pub fn as_str(&self) -> Result<&'a str> {
        let tag = self.tag()?;
        if tag != ZooType::String {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let length = self.read_u64_at(self.offset + 8)? as usize;
        if length > MAX_ALLOCATION_SIZE {
            return Err(ZooError::AllocationLimitExceeded(
                length,
                MAX_ALLOCATION_SIZE,
            ));
        }
        let start = self.offset as usize + 16;
        let end = start + length;
        let bytes = self.reader.bytes();
        if end > bytes.len() {
            return Err(ZooError::OutOfBounds(end, bytes.len()));
        }
        std::str::from_utf8(&bytes[start..end]).map_err(|_| ZooError::InvalidUtf8(self.offset))
    }

    pub fn as_binary(&self) -> Result<&'a [u8]> {
        let tag = self.tag()?;
        if tag != ZooType::Binary {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let length = self.read_u64_at(self.offset + 8)? as usize;
        if length > MAX_ALLOCATION_SIZE {
            return Err(ZooError::AllocationLimitExceeded(
                length,
                MAX_ALLOCATION_SIZE,
            ));
        }
        let start = self.offset as usize + 16;
        let end = start + length;
        let bytes = self.reader.bytes();
        if end > bytes.len() {
            return Err(ZooError::OutOfBounds(end, bytes.len()));
        }
        Ok(&bytes[start..end])
    }

    pub fn array_len(&self) -> Result<usize> {
        let tag = self.tag()?;
        if tag != ZooType::Array {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        Ok(self.read_u64_at(self.offset + 8)? as usize)
    }

    pub fn array_get(&self, index: usize) -> Result<ValueRef<'a>> {
        let len = self.array_len()?;
        if index >= len {
            return Err(ZooError::OutOfBounds(index, len));
        }
        let off = self.offset + 16 + (index as u64 * 8);
        let item_off = self.read_u64_at(off)?;
        Ok(ValueRef::new(self.reader, item_off))
    }

    pub fn object_len(&self) -> Result<usize> {
        let tag = self.tag()?;
        if tag != ZooType::Object {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        Ok(self.read_u64_at(self.offset + 8)? as usize)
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
            let key_off = self.read_u64_at(entry_off)?;
            let key_ref = ValueRef::new(self.reader, key_off);
            let stored_key = key_ref.as_str()?;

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

    pub fn packed_len(&self) -> Result<usize> {
        let tag = self.tag()?;
        if !tag.is_packed() {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        Ok(self.read_u64_at(self.offset + 8)? as usize)
    }

    pub fn packed_get(&self, index: usize) -> Result<ZooValue> {
        let len = self.packed_len()?;
        if index >= len {
            return Err(ZooError::OutOfBounds(index, len));
        }
        let tag = self.tag()?;
        let start = self.offset as usize + 16;
        let bytes = self.reader.bytes();

        match tag {
            ZooType::PackedU8 => Ok(ZooValue::U8(bytes[start + index])),
            ZooType::PackedU16 => {
                let off = start + index * 2;
                if off + 2 > bytes.len() {
                    return Err(ZooError::OutOfBounds(off + 2, bytes.len()));
                }
                Ok(ZooValue::U16(u16::from_le_bytes(
                    bytes[off..off + 2].try_into().unwrap(),
                )))
            }
            ZooType::PackedU32 => {
                let off = start + index * 4;
                if off + 4 > bytes.len() {
                    return Err(ZooError::OutOfBounds(off + 4, bytes.len()));
                }
                Ok(ZooValue::U32(u32::from_le_bytes(
                    bytes[off..off + 4].try_into().unwrap(),
                )))
            }
            ZooType::PackedU64 => {
                let off = start + index * 8;
                if off + 8 > bytes.len() {
                    return Err(ZooError::OutOfBounds(off + 8, bytes.len()));
                }
                Ok(ZooValue::U64(u64::from_le_bytes(
                    bytes[off..off + 8].try_into().unwrap(),
                )))
            }
            ZooType::PackedI8 => Ok(ZooValue::I8(bytes[start + index] as i8)),
            ZooType::PackedI16 => {
                let off = start + index * 2;
                if off + 2 > bytes.len() {
                    return Err(ZooError::OutOfBounds(off + 2, bytes.len()));
                }
                Ok(ZooValue::I16(i16::from_le_bytes(
                    bytes[off..off + 2].try_into().unwrap(),
                )))
            }
            ZooType::PackedI32 => {
                let off = start + index * 4;
                if off + 4 > bytes.len() {
                    return Err(ZooError::OutOfBounds(off + 4, bytes.len()));
                }
                Ok(ZooValue::I32(i32::from_le_bytes(
                    bytes[off..off + 4].try_into().unwrap(),
                )))
            }
            ZooType::PackedI64 => {
                let off = start + index * 8;
                if off + 8 > bytes.len() {
                    return Err(ZooError::OutOfBounds(off + 8, bytes.len()));
                }
                Ok(ZooValue::I64(i64::from_le_bytes(
                    bytes[off..off + 8].try_into().unwrap(),
                )))
            }
            ZooType::PackedF32 => {
                let off = start + index * 4;
                if off + 4 > bytes.len() {
                    return Err(ZooError::OutOfBounds(off + 4, bytes.len()));
                }
                Ok(ZooValue::F32(f32::from_le_bytes(
                    bytes[off..off + 4].try_into().unwrap(),
                )))
            }
            ZooType::PackedF64 => {
                let off = start + index * 8;
                if off + 8 > bytes.len() {
                    return Err(ZooError::OutOfBounds(off + 8, bytes.len()));
                }
                Ok(ZooValue::F64(f64::from_le_bytes(
                    bytes[off..off + 8].try_into().unwrap(),
                )))
            }
            _ => Err(ZooError::InvalidTag(tag as u8)),
        }
    }

    pub fn to_value(&self) -> Result<ZooValue> {
        self.convert_with_depth(0)
    }

    fn convert_with_depth(&self, depth: u8) -> Result<ZooValue> {
        if depth == MAX_NESTING_DEPTH {
            return Err(ZooError::MaxNestingExceeded(depth));
        }

        let tag = self.tag()?;
        match tag {
            ZooType::Null => Ok(ZooValue::Null),
            ZooType::Bool => Ok(ZooValue::Bool(self.as_bool()?)),
            ZooType::U8 => Ok(ZooValue::U8(self.as_u8()?)),
            ZooType::U16 => Ok(ZooValue::U16(self.as_u16()?)),
            ZooType::U32 => Ok(ZooValue::U32(self.as_u32()?)),
            ZooType::U64 => Ok(ZooValue::U64(self.as_u64()?)),
            ZooType::I8 => Ok(ZooValue::I8(self.as_i8()?)),
            ZooType::I16 => Ok(ZooValue::I16(self.as_i16()?)),
            ZooType::I32 => Ok(ZooValue::I32(self.as_i32()?)),
            ZooType::I64 => Ok(ZooValue::I64(self.as_i64()?)),
            ZooType::F32 => Ok(ZooValue::F32(self.as_f32()?)),
            ZooType::F64 => Ok(ZooValue::F64(self.as_f64()?)),
            ZooType::String => Ok(ZooValue::String(self.as_str()?.to_string())),
            ZooType::Binary => Ok(ZooValue::Binary(self.as_binary()?.to_vec())),
            ZooType::Array => {
                let len = self.array_len()?;
                let alloc_size = len * std::mem::size_of::<ZooValue>();
                if alloc_size > MAX_ALLOCATION_SIZE {
                    return Err(ZooError::AllocationLimitExceeded(
                        alloc_size,
                        MAX_ALLOCATION_SIZE,
                    ));
                }
                let mut items = Vec::with_capacity(len);
                for i in 0..len {
                    items.push(self.array_get(i)?.convert_with_depth(depth + 1)?);
                }
                Ok(ZooValue::Array(items))
            }
            ZooType::Object => {
                let len = self.object_len()?;
                let alloc_size = len * std::mem::size_of::<(String, ZooValue)>();
                if alloc_size > MAX_ALLOCATION_SIZE {
                    return Err(ZooError::AllocationLimitExceeded(
                        alloc_size,
                        MAX_ALLOCATION_SIZE,
                    ));
                }
                let mut entries = Vec::with_capacity(len);
                let start = self.offset + 16;
                for i in 0..len {
                    let entry_off = start + (i as u64 * 16);
                    let k_off = self.read_u64_at(entry_off)?;
                    let v_off = self.read_u64_at(entry_off + 8)?;
                    let key = ValueRef::new(self.reader, k_off).as_str()?.to_string();
                    let val = ValueRef::new(self.reader, v_off).convert_with_depth(depth + 1)?;
                    entries.push((key, val));
                }
                Ok(ZooValue::Object(entries))
            }
            _ if tag.is_packed() => match tag {
                ZooType::PackedU8 => {
                    let count = self.packed_len()?;
                    if count > MAX_ALLOCATION_SIZE {
                        return Err(ZooError::AllocationLimitExceeded(
                            count,
                            MAX_ALLOCATION_SIZE,
                        ));
                    }
                    let start = self.offset as usize + 16;
                    let bytes = self.reader.bytes();
                    if start + count > bytes.len() {
                        return Err(ZooError::OutOfBounds(start + count, bytes.len()));
                    }
                    Ok(ZooValue::PackedU8(bytes[start..start + count].to_vec()))
                }
                ZooType::PackedI8 => {
                    let count = self.packed_len()?;
                    if count > MAX_ALLOCATION_SIZE {
                        return Err(ZooError::AllocationLimitExceeded(
                            count,
                            MAX_ALLOCATION_SIZE,
                        ));
                    }
                    let start = self.offset as usize + 16;
                    let bytes = self.reader.bytes();
                    if start + count > bytes.len() {
                        return Err(ZooError::OutOfBounds(start + count, bytes.len()));
                    }
                    Ok(ZooValue::PackedI8(
                        bytes[start..start + count]
                            .iter()
                            .map(|&b| b as i8)
                            .collect(),
                    ))
                }
                ZooType::PackedU16 => self.read_packed(2).map(ZooValue::PackedU16),
                ZooType::PackedI16 => self.read_packed(2).map(ZooValue::PackedI16),
                ZooType::PackedU32 => self.read_packed(4).map(ZooValue::PackedU32),
                ZooType::PackedI32 => self.read_packed(4).map(ZooValue::PackedI32),
                ZooType::PackedU64 => self.read_packed(8).map(ZooValue::PackedU64),
                ZooType::PackedI64 => self.read_packed(8).map(ZooValue::PackedI64),
                ZooType::PackedF32 => self.read_packed(4).map(ZooValue::PackedF32),
                ZooType::PackedF64 => self.read_packed(8).map(ZooValue::PackedF64),
                _ => unreachable!(),
            },
            _ => Err(ZooError::InvalidTag(tag as u8)),
        }
    }

    fn read_packed<T: Copy + Default>(&self, item_size: usize) -> Result<Vec<T>> {
        let count = self.packed_len()?;
        if count == 0 {
            return Ok(Vec::new());
        }
        let total = count * item_size;
        if total > MAX_ALLOCATION_SIZE {
            return Err(ZooError::AllocationLimitExceeded(
                total,
                MAX_ALLOCATION_SIZE,
            ));
        }
        let start = (self.offset + 16) as usize;
        let bytes = self.reader.bytes();
        if start + total > bytes.len() {
            return Err(ZooError::OutOfBounds(start + total, bytes.len()));
        }
        unsafe {
            let ptr = bytes.as_ptr().add(start) as *const T;
            let slice = std::slice::from_raw_parts(ptr, count);
            Ok(slice.to_vec())
        }
    }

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

        for h in (1..=height).rev() {
            let items_per_branch = (page_size as u64).pow(h as u32);
            let child_idx = remaining_idx / items_per_branch;
            remaining_idx %= items_per_branch;

            // Resolve curr_off to an array node
            let node_ref = ValueRef::new(self.reader, curr_off);
            let node_len = node_ref.array_len()?;
            if child_idx >= node_len as u64 {
                return Err(ZooError::OutOfBounds(child_idx as usize, node_len));
            }

            // Get the next offset
            let next_item_ref_off = curr_off + 16 + (child_idx * 8);
            curr_off = self.read_u64_at(next_item_ref_off)?;
        }

        // Final step: index into the leaf node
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
