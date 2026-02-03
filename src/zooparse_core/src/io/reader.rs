use std::fs::File;
use std::path::Path;

use memmap2::Mmap;

use crate::constants::{FOOTER_SIZE, HEADER_SIZE, MAX_NESTING_DEPTH};
use crate::error::{Result, ZooError};
use crate::types::{FileFooter, FileHeader, ZooType, ZooValue};

pub struct ZooReader {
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
        if self.offset as usize >= bytes.len() {
            return Err(ZooError::OffsetOutOfBounds(self.offset, bytes.len() as u64));
        }
        ZooType::from_u8(bytes[self.offset as usize])
            .ok_or(ZooError::InvalidTag(bytes[self.offset as usize]))
    }

    fn read_u64_at(&self, offset: usize) -> Result<u64> {
        let bytes = self.reader.bytes();
        if offset + 8 > bytes.len() {
            return Err(ZooError::OffsetOutOfBounds(
                offset as u64,
                bytes.len() as u64,
            ));
        }
        Ok(u64::from_le_bytes(
            bytes[offset..offset + 8].try_into().unwrap(),
        ))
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
        let bytes = self.reader.bytes();
        let value_offset = self.offset as usize + 7;
        if value_offset >= bytes.len() {
            return Err(ZooError::OffsetOutOfBounds(
                value_offset as u64,
                bytes.len() as u64,
            ));
        }
        Ok(bytes[value_offset] != 0)
    }

    pub fn as_u8(&self) -> Result<u8> {
        let tag = self.tag()?;
        if tag != ZooType::U8 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let bytes = self.reader.bytes();
        let value_offset = self.offset as usize + 7;
        Ok(bytes[value_offset])
    }

    pub fn as_u16(&self) -> Result<u16> {
        let tag = self.tag()?;
        if tag != ZooType::U16 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let bytes = self.reader.bytes();
        let value_offset = self.offset as usize + 6;
        Ok(u16::from_le_bytes(
            bytes[value_offset..value_offset + 2].try_into().unwrap(),
        ))
    }

    pub fn as_u32(&self) -> Result<u32> {
        let tag = self.tag()?;
        if tag != ZooType::U32 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let bytes = self.reader.bytes();
        let value_offset = self.offset as usize + 4;
        Ok(u32::from_le_bytes(
            bytes[value_offset..value_offset + 4].try_into().unwrap(),
        ))
    }

    pub fn as_u64(&self) -> Result<u64> {
        let tag = self.tag()?;
        if tag != ZooType::U64 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        self.read_u64_at(self.offset as usize + 8)
    }

    pub fn as_i8(&self) -> Result<i8> {
        let tag = self.tag()?;
        if tag != ZooType::I8 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let bytes = self.reader.bytes();
        let value_offset = self.offset as usize + 7;
        Ok(bytes[value_offset] as i8)
    }

    pub fn as_i16(&self) -> Result<i16> {
        let tag = self.tag()?;
        if tag != ZooType::I16 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let bytes = self.reader.bytes();
        let value_offset = self.offset as usize + 6;
        Ok(i16::from_le_bytes(
            bytes[value_offset..value_offset + 2].try_into().unwrap(),
        ))
    }

    pub fn as_i32(&self) -> Result<i32> {
        let tag = self.tag()?;
        if tag != ZooType::I32 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let bytes = self.reader.bytes();
        let value_offset = self.offset as usize + 4;
        Ok(i32::from_le_bytes(
            bytes[value_offset..value_offset + 4].try_into().unwrap(),
        ))
    }

    pub fn as_i64(&self) -> Result<i64> {
        let tag = self.tag()?;
        if tag != ZooType::I64 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let bytes = self.reader.bytes();
        let value_offset = self.offset as usize + 8;
        Ok(i64::from_le_bytes(
            bytes[value_offset..value_offset + 8].try_into().unwrap(),
        ))
    }

    pub fn as_f32(&self) -> Result<f32> {
        let tag = self.tag()?;
        if tag != ZooType::F32 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let bytes = self.reader.bytes();
        let value_offset = self.offset as usize + 4;
        Ok(f32::from_le_bytes(
            bytes[value_offset..value_offset + 4].try_into().unwrap(),
        ))
    }

    pub fn as_f64(&self) -> Result<f64> {
        let tag = self.tag()?;
        if tag != ZooType::F64 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let bytes = self.reader.bytes();
        let value_offset = self.offset as usize + 8;
        Ok(f64::from_le_bytes(
            bytes[value_offset..value_offset + 8].try_into().unwrap(),
        ))
    }

    pub fn as_str(&self) -> Result<&'a str> {
        let tag = self.tag()?;
        if tag != ZooType::String {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let bytes = self.reader.bytes();
        let length = self.read_u64_at(self.offset as usize + 8)? as usize;
        let data_start = self.offset as usize + 16;
        let data_end = data_start + length;

        if data_end > bytes.len() {
            return Err(ZooError::OffsetOutOfBounds(
                data_end as u64,
                bytes.len() as u64,
            ));
        }

        std::str::from_utf8(&bytes[data_start..data_end])
            .map_err(|_| ZooError::InvalidUtf8(self.offset))
    }

    pub fn as_binary(&self) -> Result<&'a [u8]> {
        let tag = self.tag()?;
        if tag != ZooType::Binary {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        let bytes = self.reader.bytes();
        let length = self.read_u64_at(self.offset as usize + 8)? as usize;
        let data_start = self.offset as usize + 16;
        let data_end = data_start + length;

        if data_end > bytes.len() {
            return Err(ZooError::OffsetOutOfBounds(
                data_end as u64,
                bytes.len() as u64,
            ));
        }

        Ok(&bytes[data_start..data_end])
    }

    pub fn array_len(&self) -> Result<usize> {
        let tag = self.tag()?;
        if tag != ZooType::Array {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        Ok(self.read_u64_at(self.offset as usize + 8)? as usize)
    }

    pub fn array_get(&self, index: usize) -> Result<ValueRef<'a>> {
        let len = self.array_len()?;
        if index >= len {
            return Err(ZooError::OffsetOutOfBounds(index as u64, len as u64));
        }
        let offset_pos = self.offset as usize + 16 + index * 8;
        let item_offset = self.read_u64_at(offset_pos)?;
        Ok(ValueRef::new(self.reader, item_offset))
    }

    pub fn object_len(&self) -> Result<usize> {
        let tag = self.tag()?;
        if tag != ZooType::Object {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        Ok(self.read_u64_at(self.offset as usize + 8)? as usize)
    }

    pub fn object_get(&self, key: &str) -> Result<Option<ValueRef<'a>>> {
        let len = self.object_len()?;
        if len == 0 {
            return Ok(None);
        }

        let entries_start = self.offset as usize + 16;

        let mut left = 0;
        let mut right = len;

        while left < right {
            let mid = left + (right - left) / 2;
            let entry_offset = entries_start + mid * 16;
            let key_offset = self.read_u64_at(entry_offset)?;

            let key_ref = ValueRef::new(self.reader, key_offset);
            let stored_key = key_ref.as_str()?;

            match stored_key.cmp(key) {
                std::cmp::Ordering::Equal => {
                    let val_offset = self.read_u64_at(entry_offset + 8)?;
                    return Ok(Some(ValueRef::new(self.reader, val_offset)));
                }
                std::cmp::Ordering::Less => left = mid + 1,
                std::cmp::Ordering::Greater => right = mid,
            }
        }

        Ok(None)
    }

    pub fn object_keys(&self) -> Result<Vec<&'a str>> {
        let len = self.object_len()?;
        let mut keys = Vec::with_capacity(len);
        let entries_start = self.offset as usize + 16;

        for i in 0..len {
            let entry_offset = entries_start + i * 16;
            let key_offset = self.read_u64_at(entry_offset)?;
            let key_ref = ValueRef::new(self.reader, key_offset);
            keys.push(key_ref.as_str()?);
        }

        Ok(keys)
    }

    pub fn packed_len(&self) -> Result<usize> {
        let tag = self.tag()?;
        if !matches!(
            tag,
            ZooType::PackedU8
                | ZooType::PackedU16
                | ZooType::PackedU32
                | ZooType::PackedU64
                | ZooType::PackedI8
                | ZooType::PackedI16
                | ZooType::PackedI32
                | ZooType::PackedI64
                | ZooType::PackedF32
                | ZooType::PackedF64
        ) {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        Ok(self.read_u64_at(self.offset as usize + 8)? as usize)
    }

    pub fn packed_get(&self, index: usize) -> Result<ZooValue> {
        let len = self.packed_len()?;
        if index >= len {
            return Err(ZooError::OffsetOutOfBounds(index as u64, len as u64));
        }

        // Data starts after header (16 bytes)
        let data_start = self.offset as usize + 16;
        let bytes = self.reader.bytes();
        // Assuming packed_len has validated the tag, but we need it to know element size and type
        let tag = self.tag()?;

        match tag {
            ZooType::PackedU8 => {
                let pos = data_start + index;
                Ok(ZooValue::U8(bytes[pos]))
            }
            ZooType::PackedU16 => {
                let pos = data_start + index * 2;
                let val = u16::from_le_bytes(bytes[pos..pos + 2].try_into().unwrap());
                Ok(ZooValue::U16(val))
            }
            ZooType::PackedU32 => {
                let pos = data_start + index * 4;
                let val = u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
                Ok(ZooValue::U32(val))
            }
            ZooType::PackedU64 => {
                let pos = data_start + index * 8;
                let val = u64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap());
                Ok(ZooValue::U64(val))
            }
            ZooType::PackedI8 => {
                let pos = data_start + index;
                Ok(ZooValue::I8(bytes[pos] as i8))
            }
            ZooType::PackedI16 => {
                let pos = data_start + index * 2;
                let val = i16::from_le_bytes(bytes[pos..pos + 2].try_into().unwrap());
                Ok(ZooValue::I16(val))
            }
            ZooType::PackedI32 => {
                let pos = data_start + index * 4;
                let val = i32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
                Ok(ZooValue::I32(val))
            }
            ZooType::PackedI64 => {
                let pos = data_start + index * 8;
                let val = i64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap());
                Ok(ZooValue::I64(val))
            }
            ZooType::PackedF32 => {
                let pos = data_start + index * 4;
                let val = f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
                Ok(ZooValue::F32(val))
            }
            ZooType::PackedF64 => {
                let pos = data_start + index * 8;
                let val = f64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap());
                Ok(ZooValue::F64(val))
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
                let mut items = Vec::with_capacity(len);
                for i in 0..len {
                    let item_ref = self.array_get(i)?;
                    items.push(item_ref.convert_with_depth(depth + 1)?);
                }
                Ok(ZooValue::Array(items))
            }
            ZooType::Object => {
                let len = self.object_len()?;
                let mut entries = Vec::with_capacity(len);
                let entries_start = self.offset as usize + 16;

                for i in 0..len {
                    let entry_offset = entries_start + i * 16;
                    let key_offset = self.read_u64_at(entry_offset)?;
                    let val_offset = self.read_u64_at(entry_offset + 8)?;

                    let key_ref = ValueRef::new(self.reader, key_offset);
                    let val_ref = ValueRef::new(self.reader, val_offset);

                    let key = key_ref.as_str()?.to_string();
                    let val = val_ref.convert_with_depth(depth + 1)?;

                    entries.push((key, val));
                }
                Ok(ZooValue::Object(entries))
            }
            ZooType::PackedU8 => {
                let count = self.read_u64_at(self.offset as usize + 8)? as usize;
                let data_start = self.offset as usize + 16;
                let bytes = self.reader.bytes();
                Ok(ZooValue::PackedU8(
                    bytes[data_start..data_start + count].to_vec(),
                ))
            }
            ZooType::PackedU16 => self
                .read_packed(2, |bytes| u16::from_le_bytes(bytes.try_into().unwrap()))
                .map(ZooValue::PackedU16),
            ZooType::PackedU32 => self
                .read_packed(4, |bytes| u32::from_le_bytes(bytes.try_into().unwrap()))
                .map(ZooValue::PackedU32),
            ZooType::PackedU64 => self
                .read_packed(8, |bytes| u64::from_le_bytes(bytes.try_into().unwrap()))
                .map(ZooValue::PackedU64),
            ZooType::PackedI8 => {
                let count = self.read_u64_at(self.offset as usize + 8)? as usize;
                let data_start = self.offset as usize + 16;
                let bytes = self.reader.bytes();
                Ok(ZooValue::PackedI8(
                    bytes[data_start..data_start + count]
                        .iter()
                        .map(|&b| b as i8)
                        .collect(),
                ))
            }
            ZooType::PackedI16 => self
                .read_packed(2, |bytes| i16::from_le_bytes(bytes.try_into().unwrap()))
                .map(ZooValue::PackedI16),
            ZooType::PackedI32 => self
                .read_packed(4, |bytes| i32::from_le_bytes(bytes.try_into().unwrap()))
                .map(ZooValue::PackedI32),
            ZooType::PackedI64 => self
                .read_packed(8, |bytes| i64::from_le_bytes(bytes.try_into().unwrap()))
                .map(ZooValue::PackedI64),
            ZooType::PackedF32 => self
                .read_packed(4, |bytes| f32::from_le_bytes(bytes.try_into().unwrap()))
                .map(ZooValue::PackedF32),
            ZooType::PackedF64 => self
                .read_packed(8, |bytes| f64::from_le_bytes(bytes.try_into().unwrap()))
                .map(ZooValue::PackedF64),
        }
    }

    fn read_packed<T, F>(&self, elem_size: usize, convert: F) -> Result<Vec<T>>
    where
        F: Fn(&[u8]) -> T,
    {
        let count = self.read_u64_at(self.offset as usize + 8)? as usize;
        let data_start = self.offset as usize + 16;
        let bytes = self.reader.bytes();

        let mut result = Vec::with_capacity(count);
        for i in 0..count {
            let start = data_start + i * elem_size;
            result.push(convert(&bytes[start..start + elem_size]));
        }
        Ok(result)
    }
}
