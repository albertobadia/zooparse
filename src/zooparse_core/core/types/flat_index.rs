use crate::core::error::{Result, ZooError};
use xxhash_rust::xxh64::xxh64;

pub const FLAT_INDEX_FOOTER_SIZE: usize = 24;
pub const FLAT_INDEX_MAGIC: u64 = 0x5A4F494458464C54; // "ZOIDXFLT" in hex

#[derive(Debug, Clone)]
pub struct FlatIndex {
    offsets: Vec<u64>,
}

impl FlatIndex {
    pub fn new(offsets: Vec<u64>) -> Self {
        Self { offsets }
    }

    pub fn len(&self) -> u64 {
        self.offsets.len() as u64
    }

    pub fn is_empty(&self) -> bool {
        self.offsets.is_empty()
    }

    pub fn get(&self, index: u64) -> Option<u64> {
        self.offsets.get(index as usize).copied()
    }

    pub fn offsets(&self) -> &[u64] {
        &self.offsets
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut bytes = Vec::with_capacity(self.offsets.len() * 8);
        for &offset in &self.offsets {
            bytes.extend_from_slice(&offset.to_le_bytes());
        }
        xxh64(&bytes, 0)
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let data_size = self.offsets.len() * 8;
        let total_size = data_size + FLAT_INDEX_FOOTER_SIZE;
        let mut bytes = Vec::with_capacity(total_size);

        for &offset in &self.offsets {
            bytes.extend_from_slice(&offset.to_le_bytes());
        }

        bytes.extend_from_slice(&self.compute_checksum().to_le_bytes());
        bytes.extend_from_slice(&(self.offsets.len() as u64).to_le_bytes());
        bytes.extend_from_slice(&FLAT_INDEX_MAGIC.to_le_bytes());

        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < FLAT_INDEX_FOOTER_SIZE {
            return Err(ZooError::Io(std::io::Error::other(
                "FlatIndex: buffer too small",
            )));
        }

        // The flat index footer is at the end of the flat index data
        // There might be padding after it (before the file footer)
        // So we search for the magic, but only in the last few positions
        // (padding is at most 56 bytes for 8-byte alignment)
        let magic_bytes = FLAT_INDEX_MAGIC.to_le_bytes();

        // Search in the last 64 bytes for the magic (covers typical padding)
        let search_start = bytes.len().saturating_sub(64 + FLAT_INDEX_FOOTER_SIZE);
        let mut footer_end = None;

        for i in (search_start..=bytes.len() - FLAT_INDEX_FOOTER_SIZE).rev() {
            if bytes[i + 16..i + 24] == magic_bytes {
                footer_end = Some(i + FLAT_INDEX_FOOTER_SIZE);
                break;
            }
        }

        let footer_end = footer_end
            .ok_or_else(|| ZooError::Io(std::io::Error::other("FlatIndex: magic not found")))?;

        let footer_start = footer_end - FLAT_INDEX_FOOTER_SIZE;

        let length = u64::from_le_bytes(
            bytes[footer_start + 8..footer_start + 16]
                .try_into()
                .map_err(|_| ZooError::Io(std::io::Error::other("Invalid length bytes")))?,
        );

        let expected_size = (length as usize) * 8 + FLAT_INDEX_FOOTER_SIZE;
        if footer_end < expected_size {
            return Err(ZooError::Io(std::io::Error::other(
                "FlatIndex: buffer size mismatch",
            )));
        }

        let stored_checksum = u64::from_le_bytes(
            bytes[footer_start..footer_start + 8]
                .try_into()
                .map_err(|_| ZooError::Io(std::io::Error::other("Invalid checksum bytes")))?,
        );

        let data_start = footer_end - expected_size;
        let offsets: Vec<u64> = bytes[data_start..data_start + (length as usize) * 8]
            .chunks_exact(8)
            .map(|chunk| {
                u64::from_le_bytes(
                    chunk
                        .try_into()
                        .expect("chunks_exact(8) always returns 8 bytes"),
                )
            })
            .collect();

        let index = Self { offsets };
        let computed_checksum = index.compute_checksum();

        if computed_checksum != stored_checksum {
            return Err(ZooError::InvalidChecksum);
        }

        Ok(index)
    }

    pub fn total_size(&self) -> usize {
        self.offsets.len() * 8 + FLAT_INDEX_FOOTER_SIZE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_flat_index_roundtrip() {
        let offsets = vec![100, 200, 300, 400, 500];
        let index = FlatIndex::new(offsets.clone());

        let bytes = index.to_bytes();
        let parsed = FlatIndex::from_bytes(&bytes).unwrap();

        assert_eq!(parsed.offsets(), offsets.as_slice());
        assert_eq!(parsed.len(), 5);
    }

    #[test]
    fn test_flat_index_empty() {
        let index = FlatIndex::new(vec![]);
        assert!(index.is_empty());
        assert_eq!(index.len(), 0);
    }

    #[test]
    fn test_flat_index_get() {
        let offsets = vec![100, 200, 300];
        let index = FlatIndex::new(offsets);

        assert_eq!(index.get(0), Some(100));
        assert_eq!(index.get(1), Some(200));
        assert_eq!(index.get(2), Some(300));
        assert_eq!(index.get(3), None);
    }

    #[test]
    fn test_flat_index_invalid_magic() {
        let mut bytes = vec![0u8; FLAT_INDEX_FOOTER_SIZE];
        let footer_start = bytes.len() - FLAT_INDEX_FOOTER_SIZE;
        bytes[footer_start + 16..footer_start + 24].copy_from_slice(&0xDEADBEEFu64.to_le_bytes());

        let result = FlatIndex::from_bytes(&bytes);
        assert!(result.is_err());
    }

    #[test]
    fn test_flat_index_checksum_validation() {
        let offsets = vec![100, 200, 300];
        let index = FlatIndex::new(offsets);

        let mut bytes = index.to_bytes();
        bytes[0] ^= 0xFF;

        let result = FlatIndex::from_bytes(&bytes);
        assert!(matches!(result, Err(ZooError::InvalidChecksum)));
    }
}
