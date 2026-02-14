use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::core::constants::{FOOTER_SIZE, HEADER_SIZE, MAX_BUFFER_SIZE};
use crate::core::error::{Result, ZooError};
use crate::core::io::TinyCache;
use crate::core::types::{FileFooter, FileHeader, FlatIndex, ZooType};

pub(crate) mod complex;
pub(crate) mod primitives;

pub struct ZooWriter {
    pub(crate) file: File,
    pub(crate) buffer: Vec<u8>,
    pub(crate) base_offset: u64,
    pub(crate) previous_footer_offset: u64,
    pub(crate) transaction_id: u64,
    pub(crate) string_cache: TinyCache<String, u64, 1024>,
    pub(crate) flat_index_offset: u64,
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
            string_cache: TinyCache::new(),
            flat_index_offset: 0,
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
            string_cache: TinyCache::new(),
            flat_index_offset: 0,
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

        if self.flat_index_offset > 0 {
            self.update_header_flat_index()?;
        }

        Ok(new_transaction_id)
    }

    pub fn write_flat_index(&mut self, offsets: &[u64]) -> Result<u64> {
        let index = FlatIndex::new(offsets.to_vec());
        let bytes = index.to_bytes();

        self.write_padding();
        let offset = self.current_offset(); // Save offset before flush
        self.buffer.extend_from_slice(&bytes);
        self.flush()?; // Ensure index is written before footer
        self.flat_index_offset = offset;
        Ok(offset)
    }

    fn update_header_flat_index(&mut self) -> Result<()> {
        if self.flat_index_offset == 0 {
            return Ok(());
        }

        self.file.seek(SeekFrom::Start(0))?;
        let mut header_bytes = [0u8; HEADER_SIZE];
        std::io::Read::read_exact(&mut self.file, &mut header_bytes)?;

        let mut header = FileHeader::from_bytes(&header_bytes)?;
        header.flat_index_offset = self.flat_index_offset;
        let updated_bytes = header.to_bytes();

        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&updated_bytes)?;
        self.file.sync_all()?;
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::constants::MAGIC;
    use std::fs;
    use std::io::Read;

    fn temp_file(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("zooparse_test_{}", name))
    }

    #[test]
    fn test_writer_create() {
        let path = temp_file("create.zoo");
        let _ = fs::remove_file(&path);

        let writer = ZooWriter::create(&path).unwrap();
        drop(writer);

        let mut file = File::open(&path).unwrap();
        let mut bytes = vec![0u8; HEADER_SIZE];
        file.read_exact(&mut bytes).unwrap();

        assert_eq!(&bytes[0..8], &MAGIC);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_writer_commit() {
        let path = temp_file("commit.zoo");
        let _ = fs::remove_file(&path);

        let mut writer = ZooWriter::create(&path).unwrap();

        let offset = writer.current_offset();
        let tx_id = writer.commit(offset).unwrap();

        assert_eq!(tx_id, 1);

        let file_size = fs::metadata(&path).unwrap().len();
        assert!(file_size >= (HEADER_SIZE + FOOTER_SIZE) as u64);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_writer_multiple_commits() {
        let path = temp_file("multi_commit.zoo");
        let _ = fs::remove_file(&path);

        let mut writer = ZooWriter::create(&path).unwrap();

        let offset = writer.current_offset();
        let tx1 = writer.commit(offset).unwrap();
        assert_eq!(tx1, 1);

        let offset = writer.current_offset();
        let tx2 = writer.commit(offset).unwrap();
        assert_eq!(tx2, 2);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_writer_open_existing() {
        let path = temp_file("open.zoo");
        let _ = fs::remove_file(&path);

        let mut writer = ZooWriter::create(&path).unwrap();
        let offset = writer.current_offset();
        writer.commit(offset).unwrap();
        drop(writer);

        let writer = ZooWriter::open(&path).unwrap();
        assert_eq!(writer.transaction_id, 1);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_writer_open_missing_file() {
        let path = temp_file("nonexistent.zoo");
        let _ = fs::remove_file(&path);

        let result = ZooWriter::open(&path);
        assert!(result.is_err());
    }
}
