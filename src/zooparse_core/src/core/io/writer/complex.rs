use super::ZooWriter;
use crate::core::constants::{MAX_ARRAY_COUNT, MAX_OBJECT_COUNT, MAX_PACKED_COUNT};
use crate::core::error::{Result, ZooError};
use crate::core::io::builder::BigListBuilder;
use crate::core::types::{ZooType, ZooValue};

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
        // Calculate space: tag(1) + padding(7) + len(8) + offsets * 8
        let total_needed = 1 + 7 + 8 + offsets.len() * 8;
        self.reserve_space(total_needed)?;

        let offset = self.prepare_tagged_write(ZooType::Array, 7);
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
        // Calculate space: tag(1) + padding(7) + len(8) + entries * 16
        let total_needed = 1 + 7 + 8 + entries.len() * 16;
        self.reserve_space(total_needed)?;

        let offset = self.prepare_tagged_write(ZooType::Object, 7);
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
        let offset = self.prepare_tagged_write(ZooType::BigList, 7);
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

    pub fn write_compressed_string(
        &mut self,
        value: &str,
        level: i32,
        min_size: usize,
    ) -> Result<u64> {
        let bytes = value.as_bytes();
        if bytes.len() < min_size {
            return self.write_string(value);
        }
        let compressed =
            zstd::encode_all(bytes, level).map_err(|e| ZooError::Io(std::io::Error::other(e)))?;

        // Calculate space: tag(1) + padding(7) + orig_len(8) + comp_len(8) + compressed_data
        let total_needed = 1 + 7 + 8 + 8 + compressed.len();
        self.reserve_space(total_needed)?;

        let offset = self.prepare_tagged_write(ZooType::CompressedString, 7);
        self.buffer.extend((bytes.len() as u64).to_le_bytes());
        self.buffer.extend((compressed.len() as u64).to_le_bytes());
        self.buffer.extend_from_slice(&compressed);
        Ok(offset)
    }

    pub fn write_compressed_binary(
        &mut self,
        value: &[u8],
        level: i32,
        min_size: usize,
    ) -> Result<u64> {
        if value.len() < min_size {
            return self.write_binary(value);
        }
        let compressed =
            zstd::encode_all(value, level).map_err(|e| ZooError::Io(std::io::Error::other(e)))?;

        // Calculate space: tag(1) + padding(7) + orig_len(8) + comp_len(8) + compressed_data
        let total_needed = 1 + 7 + 8 + 8 + compressed.len();
        self.reserve_space(total_needed)?;

        let offset = self.prepare_tagged_write(ZooType::CompressedBinary, 7);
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
        // Reserve minimum space: tag(1) + padding(7) + count(8)
        // Actual data will be written by write_values callback
        self.reserve_space(16)?;

        let offset = self.prepare_tagged_write(tag, 7);
        self.buffer.extend((count as u64).to_le_bytes());
        write_values(&mut self.buffer);
        Ok(offset)
    }

    pub fn write_value(&mut self, value: &ZooValue) -> Result<u64> {
        self.write_value_with_depth(value, 0)
    }

    fn write_value_with_depth(&mut self, value: &ZooValue, depth: u8) -> Result<u64> {
        if depth == crate::constants::MAX_NESTING_DEPTH {
            return Err(ZooError::MaxNestingExceeded(depth));
        }

        match value {
            ZooValue::Null => Ok(self.write_null()),
            ZooValue::Bool(v) => Ok(self.write_bool(*v)),
            ZooValue::U8(v) => Ok(self.write_u8(*v)),
            ZooValue::U16(v) => Ok(self.write_u16(*v)),
            ZooValue::U32(v) => Ok(self.write_u32(*v)),
            ZooValue::U64(v) => Ok(self.write_u64(*v)),
            ZooValue::I8(v) => Ok(self.write_i8(*v)),
            ZooValue::I16(v) => Ok(self.write_i16(*v)),
            ZooValue::I32(v) => Ok(self.write_i32(*v)),
            ZooValue::I64(v) => Ok(self.write_i64(*v)),
            ZooValue::F32(v) => Ok(self.write_f32(*v)),
            ZooValue::F64(v) => Ok(self.write_f64(*v)),
            ZooValue::String(v) => self.write_string(v),
            ZooValue::Binary(v) => self.write_binary(v),
            ZooValue::Array(items) => {
                let offsets: Vec<u64> = items
                    .iter()
                    .map(|item| self.write_value_with_depth(item, depth + 1))
                    .collect::<Result<_>>()?;
                self.write_array(&offsets)
            }
            ZooValue::Object(entries) => {
                let mut entry_refs: Vec<&(String, ZooValue)> = entries.iter().collect();
                entry_refs.sort_by(|a, b| a.0.cmp(&b.0));
                for i in 1..entry_refs.len() {
                    if entry_refs[i].0 == entry_refs[i - 1].0 {
                        return Err(ZooError::DuplicateKey(entry_refs[i].0.clone()));
                    }
                }
                let offset_entries: Vec<(u64, u64)> = entry_refs
                    .iter()
                    .map(|(key, val)| {
                        let k_off = self.write_string(key)?;
                        let v_off = self.write_value_with_depth(val, depth + 1)?;
                        Ok((k_off, v_off))
                    })
                    .collect::<Result<_>>()?;
                self.write_object(&offset_entries)
            }
            ZooValue::BigList(items) => {
                let offsets: Vec<u64> = items
                    .iter()
                    .map(|item| self.write_value_with_depth(item, depth + 1))
                    .collect::<Result<_>>()?;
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
            ZooValue::CompressedString(v, lvl, min_sz) => {
                self.write_compressed_string(v, *lvl, *min_sz)
            }
            ZooValue::CompressedBinary(v, lvl, min_sz) => {
                self.write_compressed_binary(v, *lvl, *min_sz)
            }
        }
    }
}
