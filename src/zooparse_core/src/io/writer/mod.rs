use lru::LruCache;
use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::num::NonZeroUsize;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::constants::{FOOTER_SIZE, HEADER_SIZE, MAX_BUFFER_SIZE, MAX_STRING_CACHE_ENTRIES};
use crate::error::{Result, ZooError};
use crate::types::{FileFooter, FileHeader, ZooType};

pub(crate) mod complex;
pub(crate) mod primitives;

pub struct ZooWriter {
    pub(crate) file: File,
    pub(crate) buffer: Vec<u8>,
    pub(crate) base_offset: u64,
    pub(crate) previous_footer_offset: u64,
    pub(crate) transaction_id: u64,
    pub(crate) string_cache: LruCache<String, u64>,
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
            string_cache: LruCache::new(NonZeroUsize::new(MAX_STRING_CACHE_ENTRIES).unwrap()),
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

        // Map the file temporarily to find the valid footer.
        // This handles cases where the file has trailing garbage.
        let mmap = unsafe { memmap2::Mmap::map(&file)? };
        let (footer, footer_offset) = crate::io::find_footer_in_bytes(&mmap)?;

        let transaction_id = footer.transaction_id;
        let base_offset = footer_offset + FOOTER_SIZE as u64;

        Ok(Self {
            file,
            buffer: Vec::new(),
            base_offset,
            previous_footer_offset: footer_offset,
            transaction_id,
            string_cache: LruCache::new(NonZeroUsize::new(MAX_STRING_CACHE_ENTRIES).unwrap()),
        })
    }

    pub fn current_offset(&self) -> u64 {
        self.base_offset + self.buffer.len() as u64
    }

    pub fn flush(&mut self) -> Result<()> {
        if self.buffer.is_empty() {
            return Ok(());
        }
        self.file.seek(SeekFrom::Start(self.base_offset))?;
        self.file.write_all(&self.buffer)?;
        self.base_offset += self.buffer.len() as u64;
        self.buffer.clear();
        Ok(())
    }

    pub fn commit(&mut self, root_offset: u64) -> Result<u64> {
        self.write_padding();

        let new_transaction_id = self.transaction_id + 1;
        let footer = FileFooter::new(root_offset, new_transaction_id, self.previous_footer_offset);
        let footer_bytes = footer.to_bytes();

        self.buffer.extend_from_slice(&footer_bytes);

        self.file.seek(SeekFrom::Start(self.base_offset))?;
        self.file.write_all(&self.buffer)?;
        let new_total_size = self.base_offset + self.buffer.len() as u64;
        self.file.set_len(new_total_size)?;
        self.file.sync_all()?;

        let new_footer_offset = self.base_offset + self.buffer.len() as u64 - FOOTER_SIZE as u64;

        self.base_offset = new_footer_offset + FOOTER_SIZE as u64;
        self.previous_footer_offset = new_footer_offset;
        self.transaction_id = new_transaction_id;
        self.buffer.clear();

        Ok(new_transaction_id)
    }

    pub(crate) fn prepare_tagged_write(&mut self, tag: ZooType, padding: usize) -> u64 {
        self.write_padding();
        let offset = self.current_offset();
        self.buffer.push(tag as u8);
        if padding > 0 {
            self.buffer.extend(std::iter::repeat_n(0u8, padding));
        }
        offset
    }

    /// Reserves space for writing large data and flushes buffer if needed.
    /// Returns the starting offset where data should be written.
    pub(crate) fn reserve_space(&mut self, needed: usize) -> Result<u64> {
        // If the data won't fit in current buffer, flush first
        if self.buffer.len() + needed > MAX_BUFFER_SIZE {
            self.flush()?;
        }
        Ok(self.current_offset())
    }
}
