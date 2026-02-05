use std::fs::File;
use std::path::Path;

use std::num::NonZeroUsize;
use std::sync::Mutex;

use lru::LruCache;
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
    pub(crate) node_cache: Mutex<LruCache<(u64, u64), u64>>,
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

        let (footer, footer_offset) = crate::io::find_footer_in_bytes(&mmap)?;

        Ok(Self {
            file,
            mmap,
            header,
            footer,
            footer_offset,
            node_cache: Mutex::new(LruCache::new(NonZeroUsize::new(4096).unwrap())),
        })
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

        let (footer, footer_offset) = crate::io::find_footer_in_bytes(&self.mmap)?;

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

    pub fn preload(&self) -> Result<()> {
        self.mmap.advise(memmap2::Advice::WillNeed)?;
        Ok(())
    }

    pub fn advise(&self, offset: u64, len: usize, advice: memmap2::Advice) -> Result<()> {
        if (offset as usize + len) > self.mmap.len() {
            return Err(ZooError::OffsetOutOfBounds(
                offset + len as u64,
                self.mmap.len() as u64,
            ));
        }
        self.mmap.advise_range(advice, offset as usize, len)?;
        Ok(())
    }
}
