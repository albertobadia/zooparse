use super::ZooWriter;
use crate::constants::{ALIGNMENT, MAX_BINARY_LENGTH, MAX_STRING_LENGTH};
use crate::error::{Result, ZooError};
use crate::types::ZooType;

macro_rules! define_write_primitive {
    ($($name:ident, $ty:ty, $variant:ident, $padding:expr),* $(,)?) => {
        $(
            pub fn $name(&mut self, value: $ty) -> u64 {
                self.write_padding();
                let offset = self.current_offset();
                self.buffer.push(ZooType::$variant as u8);
                self.buffer.extend([0u8; $padding]);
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
        self.buffer.extend(std::iter::repeat_n(0u8, padding));
    }

    define_write_primitive!(
        write_u8, u8, U8, 6, write_u16, u16, U16, 5, write_u32, u32, U32, 3, write_u64, u64, U64,
        7, write_i8, i8, I8, 6, write_i16, i16, I16, 5, write_i32, i32, I32, 3, write_i64, i64,
        I64, 7, write_f32, f32, F32, 3, write_f64, f64, F64, 7,
    );

    pub fn write_null(&mut self) -> u64 {
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::Null as u8);
        self.buffer.extend([0u8; 7]);
        offset
    }

    pub fn write_bool(&mut self, value: bool) -> u64 {
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::Bool as u8);
        self.buffer.extend([0u8; 6]);
        self.buffer.push(if value { 1 } else { 0 });
        offset
    }

    pub fn write_string(&mut self, value: &str) -> Result<u64> {
        let bytes = value.as_bytes();
        if bytes.len() as u64 > MAX_STRING_LENGTH {
            return Err(ZooError::LengthExceedsLimit(bytes.len() as u64));
        }
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::String as u8);
        self.buffer.extend([0u8; 7]);
        self.buffer.extend((bytes.len() as u64).to_le_bytes());
        self.buffer.extend_from_slice(bytes);
        Ok(offset)
    }

    pub fn write_binary(&mut self, value: &[u8]) -> Result<u64> {
        if value.len() as u64 > MAX_BINARY_LENGTH {
            return Err(ZooError::LengthExceedsLimit(value.len() as u64));
        }
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::Binary as u8);
        self.buffer.extend([0u8; 7]);
        self.buffer.extend((value.len() as u64).to_le_bytes());
        self.buffer.extend_from_slice(value);
        Ok(offset)
    }
}
