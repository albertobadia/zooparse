use super::ValueRef;
use crate::core::constants::MAX_ALLOCATION_SIZE;
use crate::core::error::{Result, ZooError};
use crate::core::types::{ZooType, ZooValue};

/// Safely converts a byte slice to a fixed-size array.
/// Returns an error if the slice has incorrect length.
fn slice_to_array<const N: usize>(bytes: &[u8]) -> Result<[u8; N]> {
    bytes.try_into().map_err(|_| {
        ZooError::Io(std::io::Error::other(format!(
            "Expected {} bytes, got {}",
            N,
            bytes.len()
        )))
    })
}

impl<'a> ValueRef<'a> {
    pub fn packed_len(&self) -> Result<usize> {
        let tag = self.tag()?;
        if !tag.is_packed() {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        Ok(self.packed_len_unchecked())
    }

    pub(crate) fn packed_len_unchecked(&self) -> usize {
        self.read_u64_at(self.offset + 8).unwrap_or(0) as usize
    }

    pub fn packed_get(&self, index: usize) -> Result<ZooValue> {
        let len = self.packed_len_unchecked();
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
                Ok(ZooValue::U16(u16::from_le_bytes(slice_to_array(
                    &bytes[off..off + 2],
                )?)))
            }
            ZooType::PackedU32 => {
                let off = start + index * 4;
                if off + 4 > bytes.len() {
                    return Err(ZooError::OutOfBounds(off + 4, bytes.len()));
                }
                Ok(ZooValue::U32(u32::from_le_bytes(slice_to_array(
                    &bytes[off..off + 4],
                )?)))
            }
            ZooType::PackedU64 => {
                let off = start + index * 8;
                if off + 8 > bytes.len() {
                    return Err(ZooError::OutOfBounds(off + 8, bytes.len()));
                }
                Ok(ZooValue::U64(u64::from_le_bytes(slice_to_array(
                    &bytes[off..off + 8],
                )?)))
            }
            ZooType::PackedI8 => Ok(ZooValue::I8(bytes[start + index] as i8)),
            ZooType::PackedI16 => {
                let off = start + index * 2;
                if off + 2 > bytes.len() {
                    return Err(ZooError::OutOfBounds(off + 2, bytes.len()));
                }
                Ok(ZooValue::I16(i16::from_le_bytes(slice_to_array(
                    &bytes[off..off + 2],
                )?)))
            }
            ZooType::PackedI32 => {
                let off = start + index * 4;
                if off + 4 > bytes.len() {
                    return Err(ZooError::OutOfBounds(off + 4, bytes.len()));
                }
                Ok(ZooValue::I32(i32::from_le_bytes(slice_to_array(
                    &bytes[off..off + 4],
                )?)))
            }
            ZooType::PackedI64 => {
                let off = start + index * 8;
                if off + 8 > bytes.len() {
                    return Err(ZooError::OutOfBounds(off + 8, bytes.len()));
                }
                Ok(ZooValue::I64(i64::from_le_bytes(slice_to_array(
                    &bytes[off..off + 8],
                )?)))
            }
            ZooType::PackedF32 => {
                let off = start + index * 4;
                if off + 4 > bytes.len() {
                    return Err(ZooError::OutOfBounds(off + 4, bytes.len()));
                }
                Ok(ZooValue::F32(f32::from_le_bytes(slice_to_array(
                    &bytes[off..off + 4],
                )?)))
            }
            ZooType::PackedF64 => {
                let off = start + index * 8;
                if off + 8 > bytes.len() {
                    return Err(ZooError::OutOfBounds(off + 8, bytes.len()));
                }
                Ok(ZooValue::F64(f64::from_le_bytes(slice_to_array(
                    &bytes[off..off + 8],
                )?)))
            }
            _ => Err(ZooError::InvalidTag(tag as u8)),
        }
    }

    #[allow(clippy::uninit_vec)]
    pub(crate) fn read_packed<T: Copy + Default + ByteConvertible>(
        &self,
        item_size: usize,
    ) -> Result<Vec<T>> {
        let count = self.packed_len_unchecked();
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

        let mut result = Vec::with_capacity(count);

        #[cfg(target_endian = "little")]
        {
            unsafe {
                // SAFETY: We immediately fill the uninitialized memory with copy_nonoverlapping.
                // This is a high-performance path to avoid double initialization.
                #[allow(clippy::uninit_vec)]
                result.set_len(count);
                std::ptr::copy_nonoverlapping(
                    bytes.as_ptr().add(start),
                    result.as_mut_ptr() as *mut u8,
                    total,
                );
            }
        }

        #[cfg(not(target_endian = "little"))]
        {
            for i in 0..count {
                let offset = start + (i * item_size);
                let chunk = &bytes[offset..offset + item_size];
                result.push(T::from_le_bytes(chunk)?);
            }
        }

        Ok(result)
    }
}

#[allow(dead_code)]
pub(crate) trait ByteConvertible {
    fn from_le_bytes(bytes: &[u8]) -> Result<Self>
    where
        Self: Sized;
}

macro_rules! impl_byte_convertible {
    ($($t:ty),*) => {
        $(
            impl ByteConvertible for $t {
                fn from_le_bytes(bytes: &[u8]) -> Result<Self> {
                    let array = slice_to_array(bytes)?;
                    Ok(<$t>::from_le_bytes(array))
                }
            }
        )*
    };
}

impl_byte_convertible!(u16, u32, u64, i16, i32, i64, f32, f64);
