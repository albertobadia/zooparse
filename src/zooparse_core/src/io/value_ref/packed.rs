use super::ValueRef;
use crate::constants::MAX_ALLOCATION_SIZE;
use crate::error::{Result, ZooError};
use crate::types::{ZooType, ZooValue};

impl<'a> ValueRef<'a> {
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

    pub(crate) fn read_packed<T: Copy + Default>(&self, item_size: usize) -> Result<Vec<T>> {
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
}
