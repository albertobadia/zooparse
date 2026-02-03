use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::constants::{
    ALIGNMENT, FOOTER_SIZE, HEADER_SIZE, MAX_ARRAY_COUNT, MAX_BINARY_LENGTH, MAX_OBJECT_COUNT,
    MAX_PACKED_COUNT, MAX_STRING_LENGTH,
};
use crate::error::{Result, ZooError};
use crate::types::{FileFooter, FileHeader, ZooType, ZooValue};

fn align_offset(offset: u64) -> u64 {
    let remainder = offset % ALIGNMENT as u64;
    if remainder == 0 {
        offset
    } else {
        offset + (ALIGNMENT as u64 - remainder)
    }
}

pub struct BigListBuilder {
    page_size: usize,
    levels: Vec<Vec<u64>>,
    length: u64,
}

impl BigListBuilder {
    pub fn new(page_size: usize) -> Self {
        Self {
            page_size,
            levels: vec![Vec::with_capacity(page_size)],
            length: 0,
        }
    }

    pub fn append(&mut self, writer: &mut ZooWriter, item_offset: u64) -> Result<()> {
        self.levels[0].push(item_offset);
        self.length += 1;

        if self.levels[0].len() >= self.page_size {
            self.flush_level(writer, 0)?;
        }
        Ok(())
    }

    fn flush_level(&mut self, writer: &mut ZooWriter, level_idx: usize) -> Result<()> {
        let buffer = std::mem::replace(
            &mut self.levels[level_idx],
            Vec::with_capacity(self.page_size),
        );
        let node_offset = writer.write_array(&buffer)?;

        let next_level = level_idx + 1;
        if next_level >= self.levels.len() {
            self.levels.push(Vec::with_capacity(self.page_size));
        }

        self.levels[next_level].push(node_offset);
        if self.levels[next_level].len() >= self.page_size {
            self.flush_level(writer, next_level)?;
        }
        Ok(())
    }

    pub fn finish(mut self, writer: &mut ZooWriter) -> Result<u64> {
        // Flush all levels up to penultimate
        for i in 0..self.levels.len() - 1 {
            if !self.levels[i].is_empty() {
                self.flush_level(writer, i)?;
            }
        }

        let root_items = &self.levels[self.levels.len() - 1];
        let height = (self.levels.len() - 1) as u8;

        let tree_root_offset = if root_items.is_empty() && self.length == 0 {
            writer.write_array(&[])?
        } else {
            writer.write_array(root_items)?
        };

        writer.write_biglist(self.page_size as u32, height, self.length, tree_root_offset)
    }

    pub fn length(&self) -> u64 {
        self.length
    }
}

pub struct ZooWriter {
    file: File,
    buffer: Vec<u8>,
    base_offset: u64,
    previous_footer_offset: u64,
    transaction_id: u64,
}

impl ZooWriter {
    pub fn create<P: AsRef<Path>>(path: P) -> Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)?;

        let uuid = uuid::Uuid::new_v4();
        let created_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64;

        let header = FileHeader::new(*uuid.as_bytes(), created_at);
        let header_bytes = header.to_bytes();

        let mut writer = Self {
            file,
            buffer: Vec::new(),
            base_offset: HEADER_SIZE as u64,
            previous_footer_offset: 0,
            transaction_id: 0,
        };

        writer.file.write_all(&header_bytes)?;

        Ok(writer)
    }

    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let mut file = OpenOptions::new().read(true).write(true).open(path)?;

        let file_size = file.seek(SeekFrom::End(0))?;
        if file_size < (HEADER_SIZE + FOOTER_SIZE) as u64 {
            return Err(ZooError::FileTooSmall);
        }

        file.seek(SeekFrom::Start(0))?;
        let mut header_bytes = [0u8; HEADER_SIZE];
        std::io::Read::read_exact(&mut file, &mut header_bytes)?;
        FileHeader::from_bytes(&header_bytes)?;

        file.seek(SeekFrom::End(-(FOOTER_SIZE as i64)))?;
        let mut footer_bytes = [0u8; FOOTER_SIZE];
        std::io::Read::read_exact(&mut file, &mut footer_bytes)?;
        let footer = FileFooter::from_bytes(&footer_bytes)?;

        let previous_footer_offset = file_size - FOOTER_SIZE as u64;
        let transaction_id = footer.transaction_id;

        Ok(Self {
            file,
            buffer: Vec::new(),
            base_offset: file_size,
            previous_footer_offset,
            transaction_id,
        })
    }

    pub fn current_offset(&self) -> u64 {
        self.base_offset + self.buffer.len() as u64
    }

    /// Flushes the buffer to disk without committing.
    /// This is useful for large writes to avoid accumulating too much data in memory.
    /// The buffer is written to the OS buffer (but not necessarily synced to physical disk).
    /// This is much faster than sync_all() and sufficient for memory management.
    pub fn flush(&mut self) -> Result<()> {
        if self.buffer.is_empty() {
            return Ok(());
        }

        self.file.write_all(&self.buffer)?;
        // Note: We don't call sync_all() here to avoid performance penalty.
        // The OS will handle flushing to disk asynchronously.
        // Only commit() calls sync_all() to ensure durability.

        self.base_offset += self.buffer.len() as u64;
        self.buffer.clear();

        Ok(())
    }

    fn write_padding(&mut self) {
        let aligned = align_offset(self.current_offset());
        let padding = (aligned - self.current_offset()) as usize;
        self.buffer.extend(std::iter::repeat_n(0u8, padding));
    }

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

    pub fn write_u8(&mut self, value: u8) -> u64 {
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::U8 as u8);
        self.buffer.extend([0u8; 6]);
        self.buffer.push(value);
        offset
    }

    pub fn write_u16(&mut self, value: u16) -> u64 {
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::U16 as u8);
        self.buffer.extend([0u8; 5]);
        self.buffer.extend(value.to_le_bytes());
        offset
    }

    pub fn write_u32(&mut self, value: u32) -> u64 {
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::U32 as u8);
        self.buffer.extend([0u8; 3]);
        self.buffer.extend(value.to_le_bytes());
        offset
    }

    pub fn write_u64(&mut self, value: u64) -> u64 {
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::U64 as u8);
        self.buffer.extend([0u8; 7]);
        self.buffer.extend(value.to_le_bytes());
        offset
    }

    pub fn write_i8(&mut self, value: i8) -> u64 {
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::I8 as u8);
        self.buffer.extend([0u8; 6]);
        self.buffer.push(value as u8);
        offset
    }

    pub fn write_i16(&mut self, value: i16) -> u64 {
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::I16 as u8);
        self.buffer.extend([0u8; 5]);
        self.buffer.extend(value.to_le_bytes());
        offset
    }

    pub fn write_i32(&mut self, value: i32) -> u64 {
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::I32 as u8);
        self.buffer.extend([0u8; 3]);
        self.buffer.extend(value.to_le_bytes());
        offset
    }

    pub fn write_i64(&mut self, value: i64) -> u64 {
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::I64 as u8);
        self.buffer.extend([0u8; 7]);
        self.buffer.extend(value.to_le_bytes());
        offset
    }

    pub fn write_f32(&mut self, value: f32) -> u64 {
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::F32 as u8);
        self.buffer.extend([0u8; 3]);
        self.buffer.extend(value.to_le_bytes());
        offset
    }

    pub fn write_f64(&mut self, value: f64) -> u64 {
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(ZooType::F64 as u8);
        self.buffer.extend([0u8; 7]);
        self.buffer.extend(value.to_le_bytes());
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

    pub fn write_packed_u16(&mut self, values: &[u16]) -> Result<u64> {
        self.write_packed(ZooType::PackedU16, values.len(), |buf| {
            for &v in values {
                buf.extend(v.to_le_bytes());
            }
        })
    }

    pub fn write_packed_u32(&mut self, values: &[u32]) -> Result<u64> {
        self.write_packed(ZooType::PackedU32, values.len(), |buf| {
            for &v in values {
                buf.extend(v.to_le_bytes());
            }
        })
    }

    pub fn write_packed_u64(&mut self, values: &[u64]) -> Result<u64> {
        self.write_packed(ZooType::PackedU64, values.len(), |buf| {
            for &v in values {
                buf.extend(v.to_le_bytes());
            }
        })
    }

    pub fn write_packed_i8(&mut self, values: &[i8]) -> Result<u64> {
        self.write_packed(ZooType::PackedI8, values.len(), |buf| {
            for &v in values {
                buf.push(v as u8);
            }
        })
    }

    pub fn write_packed_i16(&mut self, values: &[i16]) -> Result<u64> {
        self.write_packed(ZooType::PackedI16, values.len(), |buf| {
            for &v in values {
                buf.extend(v.to_le_bytes());
            }
        })
    }

    pub fn write_packed_i32(&mut self, values: &[i32]) -> Result<u64> {
        self.write_packed(ZooType::PackedI32, values.len(), |buf| {
            for &v in values {
                buf.extend(v.to_le_bytes());
            }
        })
    }

    pub fn write_packed_i64(&mut self, values: &[i64]) -> Result<u64> {
        self.write_packed(ZooType::PackedI64, values.len(), |buf| {
            for &v in values {
                buf.extend(v.to_le_bytes());
            }
        })
    }

    pub fn write_packed_f32(&mut self, values: &[f32]) -> Result<u64> {
        self.write_packed(ZooType::PackedF32, values.len(), |buf| {
            for &v in values {
                buf.extend(v.to_le_bytes());
            }
        })
    }

    pub fn write_packed_f64(&mut self, values: &[f64]) -> Result<u64> {
        self.write_packed(ZooType::PackedF64, values.len(), |buf| {
            for &v in values {
                buf.extend(v.to_le_bytes());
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
        self.buffer.extend([0; 7]); // Padding to align 8
        self.buffer.extend(page_size.to_le_bytes());
        self.buffer.push(height);
        self.buffer.extend([0; 3]); // Padding for 8-byte alignment
        self.buffer.extend(length.to_le_bytes());
        self.buffer.extend(tree_root_offset.to_le_bytes());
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
                    .map(|item| self.write_value(item))
                    .collect::<Result<_>>()?;
                self.write_array(&offsets)
            }
            ZooValue::Object(entries) => {
                let mut sorted_entries: Vec<_> = entries.clone();
                sorted_entries.sort_by(|a, b| a.0.cmp(&b.0));

                for i in 1..sorted_entries.len() {
                    if sorted_entries[i].0 == sorted_entries[i - 1].0 {
                        return Err(ZooError::DuplicateKey(sorted_entries[i].0.clone()));
                    }
                }

                let offset_entries: Vec<(u64, u64)> = sorted_entries
                    .iter()
                    .map(|(key, val)| {
                        let key_offset = self.write_string(key)?;
                        let val_offset = self.write_value(val)?;
                        Ok((key_offset, val_offset))
                    })
                    .collect::<Result<_>>()?;

                self.write_object(&offset_entries)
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
        }
    }

    pub fn commit(&mut self, root_offset: u64) -> Result<u64> {
        self.write_padding();

        let new_transaction_id = self.transaction_id + 1;
        let footer = FileFooter::new(root_offset, new_transaction_id, self.previous_footer_offset);
        let footer_bytes = footer.to_bytes();

        self.buffer.extend_from_slice(&footer_bytes);

        self.file.write_all(&self.buffer)?;
        self.file.sync_all()?;

        let new_footer_offset = self.base_offset + self.buffer.len() as u64 - FOOTER_SIZE as u64;

        self.base_offset = new_footer_offset + FOOTER_SIZE as u64;
        self.previous_footer_offset = new_footer_offset;
        self.transaction_id = new_transaction_id;
        self.buffer.clear();

        Ok(new_transaction_id)
    }
}
