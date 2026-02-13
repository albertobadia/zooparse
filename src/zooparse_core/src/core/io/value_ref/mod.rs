use crate::core::constants::MAX_NESTING_DEPTH;
use crate::core::error::{Result, ZooError};
use crate::core::io::reader::ZooReader;
use crate::core::types::{ZooType, ZooValue};

pub(crate) mod biglist;
pub(crate) mod collections;
pub(crate) mod packed;
pub(crate) mod primitives;

#[derive(Clone, Copy)]
pub struct ValueRef<'a> {
    pub(crate) reader: &'a ZooReader,
    pub(crate) offset: u64,
}

impl<'a> ValueRef<'a> {
    pub fn new(reader: &'a ZooReader, offset: u64) -> Self {
        Self { reader, offset }
    }

    pub fn offset(&self) -> u64 {
        self.offset
    }

    pub fn tag(&self) -> Result<ZooType> {
        if let Some(tag) = self.reader.tag_cache.get(&self.offset) {
            return Ok(tag);
        }

        let bytes = self.reader.bytes();
        let off = self.offset as usize;
        if off >= bytes.len() {
            return Err(ZooError::OffsetOutOfBounds(self.offset, bytes.len() as u64));
        }

        // Prefetch the tag and the next few bytes (length/offset)
        crate::io::prefetch_read(unsafe { bytes.as_ptr().add(off) });

        let tag = ZooType::from_u8(bytes[off]).ok_or(ZooError::InvalidTag(bytes[off]))?;
        self.reader.tag_cache.put(self.offset, tag);
        Ok(tag)
    }

    pub fn read_u64_at(&self, offset: u64) -> Result<u64> {
        let bytes = self.reader.bytes();
        let off = offset as usize;
        if off + 8 > bytes.len() {
            return Err(ZooError::OffsetOutOfBounds(offset, bytes.len() as u64));
        }
        let slice = &bytes[off..off + 8];
        let array: [u8; 8] = slice
            .try_into()
            .map_err(|_| ZooError::Io(std::io::Error::other("Failed to convert slice to array")))?;
        Ok(u64::from_le_bytes(array))
    }

    pub fn to_value(&self) -> Result<ZooValue> {
        self.convert_with_depth(0)
    }

    pub(crate) fn convert_with_depth(&self, depth: u8) -> Result<ZooValue> {
        let tag = self.tag()?;
        self.convert_with_depth_tagged(depth, tag)
    }

    pub(crate) fn convert_with_depth_tagged(&self, depth: u8, tag: ZooType) -> Result<ZooValue> {
        if depth == MAX_NESTING_DEPTH {
            return Err(ZooError::MaxNestingExceeded(depth));
        }

        match tag {
            ZooType::Null => Ok(ZooValue::Null),
            ZooType::Bool => Ok(ZooValue::Bool(self.as_bool_unchecked())),
            ZooType::U8 => Ok(ZooValue::U8(self.as_u8_unchecked())),
            ZooType::U16 => Ok(ZooValue::U16(self.as_u16_unchecked())),
            ZooType::U32 => Ok(ZooValue::U32(self.as_u32_unchecked())),
            ZooType::U64 => Ok(ZooValue::U64(self.as_u64_unchecked())),
            ZooType::I8 => Ok(ZooValue::I8(self.as_i8_unchecked())),
            ZooType::I16 => Ok(ZooValue::I16(self.as_i16_unchecked())),
            ZooType::I32 => Ok(ZooValue::I32(self.as_i32_unchecked())),
            ZooType::I64 => Ok(ZooValue::I64(self.as_i64_unchecked())),
            ZooType::F32 => Ok(ZooValue::F32(self.as_f32_unchecked())),
            ZooType::F64 => Ok(ZooValue::F64(self.as_f64_unchecked())),
            ZooType::String => Ok(ZooValue::String(self.as_str_unchecked()?.to_string())),
            ZooType::Binary => Ok(ZooValue::Binary(self.as_binary_unchecked()?.to_vec())),
            ZooType::CompressedString => Ok(ZooValue::String(self.decompress_string()?)),
            ZooType::CompressedBinary => Ok(ZooValue::Binary(self.decompress_binary()?)),
            ZooType::BigList => Err(ZooError::Io(std::io::Error::other(
                "BigList cannot be materialized to ZooValue - use lazy access",
            ))),
            ZooType::CompressedArray | ZooType::CompressedObject => {
                Err(ZooError::InvalidTag(tag as u8))
            }
            ZooType::Array => {
                let len = self.array_len_unchecked();
                let alloc_size = len * std::mem::size_of::<ZooValue>();
                if alloc_size > crate::constants::MAX_ALLOCATION_SIZE {
                    return Err(ZooError::AllocationLimitExceeded(
                        alloc_size,
                        crate::constants::MAX_ALLOCATION_SIZE,
                    ));
                }
                let mut items = Vec::with_capacity(len);
                for i in 0..len {
                    items.push(self.array_get(i)?.convert_with_depth(depth + 1)?);
                }
                Ok(ZooValue::Array(items))
            }
            ZooType::Object => {
                let len = self.object_len_unchecked();
                let alloc_size = len * std::mem::size_of::<(String, ZooValue)>();
                if alloc_size > crate::constants::MAX_ALLOCATION_SIZE {
                    return Err(ZooError::AllocationLimitExceeded(
                        alloc_size,
                        crate::constants::MAX_ALLOCATION_SIZE,
                    ));
                }
                let mut entries = Vec::with_capacity(len);
                for i in 0..len {
                    let (key, val_ref) = self.object_get_entry_at(i)?;
                    let val = val_ref.convert_with_depth(depth + 1)?;
                    entries.push((key.to_string(), val));
                }
                Ok(ZooValue::Object(entries))
            }
            _ if tag.is_packed() => match tag {
                ZooType::PackedU8 => {
                    let count = self.packed_len_unchecked();
                    if count > crate::constants::MAX_ALLOCATION_SIZE {
                        return Err(ZooError::AllocationLimitExceeded(
                            count,
                            crate::constants::MAX_ALLOCATION_SIZE,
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
                    let count = self.packed_len_unchecked();
                    if count > crate::constants::MAX_ALLOCATION_SIZE {
                        return Err(ZooError::AllocationLimitExceeded(
                            count,
                            crate::constants::MAX_ALLOCATION_SIZE,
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
                _ => {
                    macro_rules! handle_packed {
                        ($($variant:ident, $size:expr),*) => {
                            match tag {
                                $(ZooType::$variant => self.read_packed($size).map(ZooValue::$variant),)*
                                _ => unreachable!(),
                            }
                        }
                    }
                    handle_packed!(
                        PackedU16, 2, PackedI16, 2, PackedU32, 4, PackedI32, 4, PackedU64, 8,
                        PackedI64, 8, PackedF32, 4, PackedF64, 8
                    )
                }
            },
            _ => Err(ZooError::InvalidTag(tag as u8)),
        }
    }
}
