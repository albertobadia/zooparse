use super::ZooWriter;
use crate::constants::{ALIGNMENT, MAX_BINARY_LENGTH, MAX_STRING_LENGTH};
use crate::error::{Result, ZooError};
use crate::types::ZooType;

macro_rules! define_write_primitive {
    ($($name:ident, $ty:ty, $variant:ident, $padding:expr),* $(,)?) => {
        $(
            pub fn $name(&mut self, value: $ty) -> u64 {
                let offset = self.prepare_tagged_write(ZooType::$variant, $padding);
                self.buffer.extend(value.to_le_bytes());
                offset
            }
        )*
    }
}

fn align_offset(offset: u64) -> u64 {
    let remainder = offset % ALIGNMENT as u64;
    if remainder == 0 {
        offset
    } else {
        offset + (ALIGNMENT as u64 - remainder)
    }
}

impl ZooWriter {
    pub(crate) fn write_padding(&mut self) {
        let aligned = align_offset(self.current_offset());
        let padding = (aligned - self.current_offset()) as usize;
        if padding > 0 {
            self.buffer.resize(self.buffer.len() + padding, 0);
        }
    }

    define_write_primitive!(
        write_u8, u8, U8, 6, write_u16, u16, U16, 5, write_u32, u32, U32, 3, write_u64, u64, U64,
        7, write_i8, i8, I8, 6, write_i16, i16, I16, 5, write_i32, i32, I32, 3, write_i64, i64,
        I64, 7, write_f32, f32, F32, 3, write_f64, f64, F64, 7,
    );

    pub fn write_null(&mut self) -> u64 {
        self.prepare_tagged_write(ZooType::Null, 7)
    }

    pub fn write_bool(&mut self, value: bool) -> u64 {
        let offset = self.prepare_tagged_write(ZooType::Bool, 6);
        self.buffer.push(if value { 1 } else { 0 });
        offset
    }

    pub fn write_string(&mut self, value: &str) -> Result<u64> {
        // Check cache first
        if let Some(&offset) = self.string_cache.get(value) {
            return Ok(offset);
        }

        let bytes = value.as_bytes();
        if bytes.len() as u64 > MAX_STRING_LENGTH {
            return Err(ZooError::LengthExceedsLimit(bytes.len() as u64));
        }

        // Calculate total space needed: tag(1) + padding(7) + len(8) + data
        let total_needed = 1 + 7 + 8 + bytes.len();
        self.reserve_space(total_needed)?;

        let offset = self.prepare_tagged_write(ZooType::String, 7);
        self.buffer.extend((bytes.len() as u64).to_le_bytes());
        self.buffer.extend_from_slice(bytes);

        // Cache short to medium strings using LRU cache with bounded memory.
        if bytes.len() <= 1024 {
            self.string_cache.put(value.to_string(), offset);
        }

        Ok(offset)
    }

    pub fn write_binary(&mut self, value: &[u8]) -> Result<u64> {
        if value.len() as u64 > MAX_BINARY_LENGTH {
            return Err(ZooError::LengthExceedsLimit(value.len() as u64));
        }

        // Calculate total space needed: tag(1) + padding(7) + len(8) + data
        let total_needed = 1 + 7 + 8 + value.len();
        self.reserve_space(total_needed)?;

        let offset = self.prepare_tagged_write(ZooType::Binary, 7);
        self.buffer.extend((value.len() as u64).to_le_bytes());
        self.buffer.extend_from_slice(value);
        Ok(offset)
    }
}
