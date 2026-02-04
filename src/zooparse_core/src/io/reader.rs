use std::fs::File;
use std::path::Path;

use memmap2::Mmap;

use crate::constants::{FOOTER_SIZE, HEADER_SIZE};
use crate::error::{Result, ZooError};
use crate::io::ValueRef;
use crate::types::{FileFooter, FileHeader};

pub struct ZooReader {
    file: File,
    mmap: Mmap,
    header: FileHeader,
    footer: FileFooter,
    footer_offset: u64,
}

impl ZooReader {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let file = File::open(path)?;
        let mmap = unsafe { Mmap::map(&file)? };

        if mmap.len() < HEADER_SIZE + FOOTER_SIZE {
            return Err(ZooError::FileTooSmall);
        }

        let header_bytes: &[u8; HEADER_SIZE] = mmap[0..HEADER_SIZE].try_into().unwrap();
        let header = FileHeader::from_bytes(header_bytes)?;

        let (footer, footer_offset) = Self::find_valid_footer(&mmap)?;

        Ok(Self {
            file,
            mmap,
            header,
            footer,
            footer_offset,
        })
    }

    fn find_valid_footer(mmap: &Mmap) -> Result<(FileFooter, u64)> {
        let file_size = mmap.len() as u64;
        if file_size < (HEADER_SIZE + FOOTER_SIZE) as u64 {
            return Err(ZooError::FileTooSmall);
        }

        let mut offset = file_size - FOOTER_SIZE as u64;

        loop {
            // Search for MAGIC bytes backwards
            // MAGIC is located in the last 8 bytes of the footer
            let magic_start = (offset + 56) as usize;
            if mmap[magic_start..magic_start + 8] == crate::constants::MAGIC {
                let footer_bytes: &[u8; FOOTER_SIZE] = mmap
                    [offset as usize..(offset + FOOTER_SIZE as u64) as usize]
                    .try_into()
                    .unwrap();

                if let Ok(footer) = FileFooter::from_bytes(footer_bytes) {
                    return Ok((footer, offset));
                }
            }

            if offset <= HEADER_SIZE as u64 {
                break;
            }
            offset -= 1;
        }

        Err(ZooError::NoValidFooter)
    }

    pub fn header(&self) -> &FileHeader {
        &self.header
    }

    pub fn footer(&self) -> &FileFooter {
        &self.footer
    }

    pub fn transaction_id(&self) -> u64 {
        self.footer.transaction_id
    }

    pub fn root(&self) -> ValueRef<'_> {
        ValueRef::new(self, self.footer.root_offset)
    }

    pub fn refresh(&mut self) -> Result<bool> {
        let old_tx = self.footer.transaction_id;

        let current_file_size = self.file.metadata()?.len();

        if current_file_size > self.mmap.len() as u64 {
            self.mmap = unsafe { Mmap::map(&self.file)? };
        }

        let (footer, footer_offset) = Self::find_valid_footer(&self.mmap)?;

        if footer.transaction_id > old_tx {
            self.footer = footer;
            self.footer_offset = footer_offset;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn has_trailing_garbage(&self) -> bool {
        let expected_size = self.footer_offset + FOOTER_SIZE as u64;
        self.mmap.len() as u64 != expected_size
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        &self.mmap
    }

    pub(crate) fn get_byte(&self, offset: usize) -> Result<u8> {
        if offset >= self.mmap.len() {
            return Err(ZooError::OutOfBounds(offset, self.mmap.len()));
        }
        Ok(self.mmap[offset])
    }
}
