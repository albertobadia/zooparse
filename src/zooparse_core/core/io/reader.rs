use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use memmap2::Mmap;

use crate::core::constants::{FOOTER_SIZE, HEADER_SIZE};
use crate::core::error::{Result, ZooError};
use crate::core::io::{ShardedTinyCache, ValueRef};
use crate::core::types::{FileFooter, FileHeader, FlatIndex, ZooType};

pub struct ZooReader {
    path: PathBuf,
    mmap: Mmap,
    header: FileHeader,
    footer: FileFooter,
    footer_offset: u64,
    pub(crate) tag_cache: ShardedTinyCache<u64, ZooType, 1024, 16>,
    flat_index: OnceLock<Option<FlatIndex>>,
}

impl ZooReader {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let file = File::open(&path)?;
        let mmap = unsafe { Mmap::map(&file)? };

        if mmap.len() < HEADER_SIZE + FOOTER_SIZE {
            return Err(ZooError::FileTooSmall);
        }

        let header_bytes: &[u8; HEADER_SIZE] = mmap[0..HEADER_SIZE].try_into().unwrap();
        let header = FileHeader::from_bytes(header_bytes)?;

        let (footer, footer_offset) = crate::io::find_footer_in_bytes(&mmap)?;

        Ok(Self {
            path,
            mmap,
            header,
            footer,
            footer_offset,
            tag_cache: ShardedTinyCache::new(),
            flat_index: OnceLock::new(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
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

    pub fn has_flat_index(&self) -> bool {
        self.header.has_flat_index()
    }

    pub fn flat_index(&self) -> Option<&FlatIndex> {
        let index = self.flat_index.get_or_init(|| {
            let offset = self.header.flat_index_offset;
            if offset == 0 {
                return None;
            }

            let end = self.footer_offset as usize;
            let start = offset as usize;

            if start >= end {
                return None;
            }

            let index_bytes = &self.mmap[start..end];
            FlatIndex::from_bytes(index_bytes).ok()
        });

        index.as_ref()
    }

    pub fn flat_index_len(&self) -> Option<u64> {
        self.flat_index().map(|idx| idx.len())
    }
}
