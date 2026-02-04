use super::ValueRef;
use crate::constants::MAX_ALLOCATION_SIZE;
use crate::error::{Result, ZooError};
use crate::types::ZooType;

macro_rules! define_as_num {
    ($($name:ident, $ty:ty, $variant:ident, $size:expr),* $(,)?) => {
        $(
            pub fn $name(&self) -> Result<$ty> {
                let tag = self.tag()?;
                if tag != ZooType::$variant {
                    return Err(ZooError::InvalidTag(tag as u8));
                }
                let off = self.offset as usize + (8 - $size);
                let bytes = self.reader.bytes();
                if off + $size > bytes.len() {
                    return Err(ZooError::OutOfBounds(off + $size, bytes.len()));
                }
                Ok(<$ty>::from_le_bytes(bytes[off..off + $size].try_into().unwrap()))
            }
        )*
    }
}

impl<'a> ValueRef<'a> {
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

    define_as_num!(
        as_u16, u16, U16, 2, as_i16, i16, I16, 2, as_u32, u32, U32, 4, as_i32, i32, I32, 4, as_f32,
        f32, F32, 4,
    );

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

    pub fn decompress_string(&self) -> Result<String> {
        let tag = self.tag()?;
        if tag != ZooType::CompressedString {
            return Err(ZooError::InvalidTag(tag as u8));
        }

        let uncompressed_len = self.read_u64_at(self.offset + 8)? as usize;
        let compressed_len = self.read_u64_at(self.offset + 16)? as usize;

        if uncompressed_len > MAX_ALLOCATION_SIZE {
            return Err(ZooError::AllocationLimitExceeded(
                uncompressed_len,
                MAX_ALLOCATION_SIZE,
            ));
        }

        let start = self.offset as usize + 24;
        let end = start + compressed_len;
        let bytes = self.reader.bytes();
        if end > bytes.len() {
            return Err(ZooError::OutOfBounds(end, bytes.len()));
        }

        let decompressed = zstd::decode_all(&bytes[start..end])
            .map_err(|e| ZooError::Io(std::io::Error::other(e)))?;

        String::from_utf8(decompressed).map_err(|_| ZooError::InvalidUtf8(self.offset))
    }

    pub fn decompress_binary(&self) -> Result<Vec<u8>> {
        let tag = self.tag()?;
        if tag != ZooType::CompressedBinary {
            return Err(ZooError::InvalidTag(tag as u8));
        }

        let uncompressed_len = self.read_u64_at(self.offset + 8)? as usize;
        let compressed_len = self.read_u64_at(self.offset + 16)? as usize;

        if uncompressed_len > MAX_ALLOCATION_SIZE {
            return Err(ZooError::AllocationLimitExceeded(
                uncompressed_len,
                MAX_ALLOCATION_SIZE,
            ));
        }

        let start = self.offset as usize + 24;
        let end = start + compressed_len;
        let bytes = self.reader.bytes();
        if end > bytes.len() {
            return Err(ZooError::OutOfBounds(end, bytes.len()));
        }

        zstd::decode_all(&bytes[start..end]).map_err(|e| ZooError::Io(std::io::Error::other(e)))
    }
}
