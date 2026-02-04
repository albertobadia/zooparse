use super::ZooWriter;
use crate::constants::{MAX_ARRAY_COUNT, MAX_OBJECT_COUNT, MAX_PACKED_COUNT};
use crate::error::{Result, ZooError};
use crate::io::builder::BigListBuilder;
use crate::types::{ZooType, ZooValue};

const ZSTD_MIN_SIZE: usize = 1024;

macro_rules! define_write_packed {
    ($($name:ident, $ty:ty, $variant:ident),* $(,)?) => {
        $(
            pub fn $name(&mut self, values: &[$ty]) -> Result<u64> {
                self.write_packed(ZooType::$variant, values.len(), |buf| {
                    for &v in values {
                        buf.extend(v.to_le_bytes());
                    }
                })
            }
        )*
    }
}

impl ZooWriter {
    pub fn write_array(&mut self, offsets: &[u64]) -> Result<u64> {
        if offsets.len() as u64 > MAX_ARRAY_COUNT {
            return Err(ZooError::CountExceedsLimit(offsets.len() as u64));
        }
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::Array as u8);
        self.buffer.extend([0u8; 7]);
        self.buffer.extend((offsets.len() as u64).to_le_bytes());
        for &item_offset in offsets {
            self.buffer.extend(item_offset.to_le_bytes());
        }
        Ok(offset)
    }

    define_write_packed!(
        write_packed_u16,
        u16,
        PackedU16,
        write_packed_u32,
        u32,
        PackedU32,
        write_packed_u64,
        u64,
        PackedU64,
        write_packed_i16,
        i16,
        PackedI16,
        write_packed_i32,
        i32,
        PackedI32,
        write_packed_i64,
        i64,
        PackedI64,
        write_packed_f32,
        f32,
        PackedF32,
        write_packed_f64,
        f64,
        PackedF64,
    );

    pub fn write_object(&mut self, entries: &[(u64, u64)]) -> Result<u64> {
        if entries.len() as u64 > MAX_OBJECT_COUNT {
            return Err(ZooError::CountExceedsLimit(entries.len() as u64));
        }
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::Object as u8);
        self.buffer.extend([0u8; 7]);
        self.buffer.extend((entries.len() as u64).to_le_bytes());
        for &(key_offset, val_offset) in entries {
            self.buffer.extend(key_offset.to_le_bytes());
            self.buffer.extend(val_offset.to_le_bytes());
        }
        Ok(offset)
    }

    pub fn write_packed_u8(&mut self, values: &[u8]) -> Result<u64> {
        self.write_packed(ZooType::PackedU8, values.len(), |buf| {
            buf.extend_from_slice(values)
        })
    }

    pub fn write_packed_i8(&mut self, values: &[i8]) -> Result<u64> {
        self.write_packed(ZooType::PackedI8, values.len(), |buf| {
            for &v in values {
                buf.push(v as u8);
            }
        })
    }

    pub fn write_biglist(
        &mut self,
        page_size: u32,
        height: u8,
        length: u64,
        tree_root_offset: u64,
    ) -> Result<u64> {
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::BigList as u8);
        self.buffer.extend([0; 7]);
        self.buffer.extend(page_size.to_le_bytes());
        self.buffer.push(height);
        self.buffer.extend([0; 3]);
        self.buffer.extend(length.to_le_bytes());
        self.buffer.extend(tree_root_offset.to_le_bytes());
        Ok(offset)
    }

    pub fn write_biglist_from_offsets(&mut self, offsets: &[u64]) -> Result<u64> {
        let mut builder = BigListBuilder::new(1024);
        for &offset in offsets {
            builder.append(self, offset)?;
        }
        builder.finish(self)
    }

    pub fn write_compressed_string(&mut self, value: &str, level: i32) -> Result<u64> {
        let bytes = value.as_bytes();
        if bytes.len() < ZSTD_MIN_SIZE {
            return self.write_string(value);
        }
        let compressed =
            zstd::encode_all(bytes, level).map_err(|e| ZooError::Io(std::io::Error::other(e)))?;
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::CompressedString as u8);
        self.buffer.extend([0u8; 7]);
        self.buffer.extend((bytes.len() as u64).to_le_bytes());
        self.buffer.extend((compressed.len() as u64).to_le_bytes());
        self.buffer.extend_from_slice(&compressed);
        Ok(offset)
    }

    pub fn write_compressed_binary(&mut self, value: &[u8], level: i32) -> Result<u64> {
        if value.len() < ZSTD_MIN_SIZE {
            return self.write_binary(value);
        }
        let compressed =
            zstd::encode_all(value, level).map_err(|e| ZooError::Io(std::io::Error::other(e)))?;
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::CompressedBinary as u8);
        self.buffer.extend([0u8; 7]);
        self.buffer.extend((value.len() as u64).to_le_bytes());
        self.buffer.extend((compressed.len() as u64).to_le_bytes());
        self.buffer.extend_from_slice(&compressed);
        Ok(offset)
    }

    fn write_packed<F>(&mut self, tag: ZooType, count: usize, write_values: F) -> Result<u64>
    where
        F: FnOnce(&mut Vec<u8>),
    {
        if count as u64 > MAX_PACKED_COUNT {
            return Err(ZooError::CountExceedsLimit(count as u64));
        }
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(tag as u8);
        self.buffer.extend([0u8; 7]);
        self.buffer.extend((count as u64).to_le_bytes());
        write_values(&mut self.buffer);
        Ok(offset)
    }

    pub fn write_value(&mut self, value: &ZooValue) -> Result<u64> {
        macro_rules! handle_variants {
            ($($variant:ident, $method:ident),*) => {
                match value {
                    $(ZooValue::$variant(v) => Ok(self.$method(*v)),)*
                    ZooValue::Null => Ok(self.write_null()),
                    ZooValue::Bool(v) => Ok(self.write_bool(*v)),
                    ZooValue::String(v) => self.write_string(v),
                    ZooValue::Binary(v) => self.write_binary(v),
                    ZooValue::Array(items) => {
                        let offsets: Vec<u64> = items.iter().map(|item| self.write_value(item)).collect::<Result<_>>()?;
                        self.write_array(&offsets)
                    }
                    ZooValue::Object(entries) => {
                        let mut sorted_entries = entries.clone();
                        sorted_entries.sort_by(|a, b| a.0.cmp(&b.0));
                        for i in 1..sorted_entries.len() {
                            if sorted_entries[i].0 == sorted_entries[i-1].0 {
                                return Err(ZooError::DuplicateKey(sorted_entries[i].0.clone()));
                            }
                        }
                        let offset_entries: Vec<(u64, u64)> = sorted_entries.iter().map(|(key, val)| {
                            let k_off = self.write_string(key)?;
                            let v_off = self.write_value(val)?;
                            Ok((k_off, v_off))
                        }).collect::<Result<_>>()?;
                        self.write_object(&offset_entries)
                    }
                    ZooValue::BigList(items) => {
                        let offsets: Vec<u64> = items.iter().map(|item| self.write_value(item)).collect::<Result<_>>()?;
                        self.write_biglist_from_offsets(&offsets)
                    }
                    ZooValue::PackedU8(v) => self.write_packed_u8(v),
                    ZooValue::PackedU16(v) => self.write_packed_u16(v),
                    ZooValue::PackedU32(v) => self.write_packed_u32(v),
                    ZooValue::PackedU64(v) => self.write_packed_u64(v),
                    ZooValue::PackedI8(v) => self.write_packed_i8(v),
                    ZooValue::PackedI16(v) => self.write_packed_i16(v),
                    ZooValue::PackedI32(v) => self.write_packed_i32(v),
                    ZooValue::PackedI64(v) => self.write_packed_i64(v),
                    ZooValue::PackedF32(v) => self.write_packed_f32(v),
                    ZooValue::PackedF64(v) => self.write_packed_f64(v),
                    ZooValue::CompressedString(v, lvl) => self.write_compressed_string(v, *lvl),
                    ZooValue::CompressedBinary(v, lvl) => self.write_compressed_binary(v, *lvl),
                }
            }
        }
        handle_variants!(
            U8, write_u8, U16, write_u16, U32, write_u32, U64, write_u64, I8, write_i8, I16,
            write_i16, I32, write_i32, I64, write_i64, F32, write_f32, F64, write_f64
        )
    }
}
