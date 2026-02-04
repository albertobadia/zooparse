use super::ValueRef;
use crate::constants::MAX_ALLOCATION_SIZE;
use crate::error::{Result, ZooError};
use crate::types::ZooType;

macro_rules! define_as_num {
    ($($name:ident, $unchecked_name:ident, $ty:ty, $variant:ident, $size:expr),* $(,)?) => {
        $(
            pub fn $name(&self) -> Result<$ty> {
                let tag = self.tag()?;
                if tag != ZooType::$variant {
                    return Err(ZooError::InvalidTag(tag as u8));
                }
                Ok(self.$unchecked_name())
            }

            pub(crate) fn $unchecked_name(&self) -> $ty {
                let off = self.offset as usize + (8 - $size);
                let bytes = self.reader.bytes();
                <$ty>::from_le_bytes(bytes[off..off + $size].try_into().unwrap())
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
        Ok(self.as_bool_unchecked())
    }

    pub(crate) fn as_bool_unchecked(&self) -> bool {
        let off = self.offset as usize + 7;
        self.reader.bytes()[off] != 0
    }

    pub fn as_u8(&self) -> Result<u8> {
        let tag = self.tag()?;
        if tag != ZooType::U8 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        Ok(self.as_u8_unchecked())
    }

    pub(crate) fn as_u8_unchecked(&self) -> u8 {
        self.reader.bytes()[self.offset as usize + 7]
    }

    pub fn as_i8(&self) -> Result<i8> {
        let tag = self.tag()?;
        if tag != ZooType::I8 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        Ok(self.as_i8_unchecked())
    }

    pub(crate) fn as_i8_unchecked(&self) -> i8 {
        self.reader.bytes()[self.offset as usize + 7] as i8
    }

    define_as_num!(
        as_u16,
        as_u16_unchecked,
        u16,
        U16,
        2,
        as_i16,
        as_i16_unchecked,
        i16,
        I16,
        2,
        as_u32,
        as_u32_unchecked,
        u32,
        U32,
        4,
        as_i32,
        as_i32_unchecked,
        i32,
        I32,
        4,
        as_f32,
        as_f32_unchecked,
        f32,
        F32,
        4
    );

    pub fn as_u64(&self) -> Result<u64> {
        let tag = self.tag()?;
        if tag != ZooType::U64 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        Ok(self.as_u64_unchecked())
    }

    pub(crate) fn as_u64_unchecked(&self) -> u64 {
        let off = (self.offset + 8) as usize;
        u64::from_le_bytes(self.reader.bytes()[off..off + 8].try_into().unwrap())
    }

    pub fn as_i64(&self) -> Result<i64> {
        let tag = self.tag()?;
        if tag != ZooType::I64 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        Ok(self.as_i64_unchecked())
    }

    pub(crate) fn as_i64_unchecked(&self) -> i64 {
        self.as_u64_unchecked() as i64
    }

    pub fn as_f64(&self) -> Result<f64> {
        let tag = self.tag()?;
        if tag != ZooType::F64 {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        Ok(self.as_f64_unchecked())
    }

    pub(crate) fn as_f64_unchecked(&self) -> f64 {
        let off = (self.offset + 8) as usize;
        f64::from_le_bytes(self.reader.bytes()[off..off + 8].try_into().unwrap())
    }

    pub fn as_str(&self) -> Result<&'a str> {
        let tag = self.tag()?;
        if tag != ZooType::String {
            return Err(ZooError::InvalidTag(tag as u8));
        }
        self.as_str_unchecked()
    }

    pub(crate) fn as_str_unchecked(&self) -> Result<&'a str> {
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
        self.as_binary_unchecked()
    }

    pub(crate) fn as_binary_unchecked(&self) -> Result<&'a [u8]> {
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
