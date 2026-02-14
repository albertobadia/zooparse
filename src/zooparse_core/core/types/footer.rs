use crate::core::constants::{FOOTER_SIZE, MAGIC};
use crate::core::error::{Result, ZooError};
use xxhash_rust::xxh64::xxh64;

#[derive(Debug, Clone)]
pub struct FileFooter {
    pub root_offset: u64,
    pub transaction_id: u64,
    pub checksum: u64,
    pub previous_footer_offset: u64,
}

impl FileFooter {
    pub fn new(root_offset: u64, transaction_id: u64, previous_footer_offset: u64) -> Self {
        let mut footer = Self {
            root_offset,
            transaction_id,
            checksum: 0,
            previous_footer_offset,
        };
        footer.checksum = footer.compute_checksum();
        footer
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut bytes = [0u8; 56];
        bytes[0..8].copy_from_slice(&self.root_offset.to_le_bytes());
        bytes[8..16].copy_from_slice(&self.transaction_id.to_le_bytes());
        bytes[24..32].copy_from_slice(&self.previous_footer_offset.to_le_bytes());
        xxh64(&bytes, 0)
    }

    pub fn from_bytes(bytes: &[u8; FOOTER_SIZE]) -> Result<Self> {
        if bytes[56..64] != MAGIC {
            return Err(ZooError::InvalidMagic);
        }

        let root_offset = u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]);
        let transaction_id = u64::from_le_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]);
        let checksum = u64::from_le_bytes([
            bytes[16], bytes[17], bytes[18], bytes[19], bytes[20], bytes[21], bytes[22], bytes[23],
        ]);
        let previous_footer_offset = u64::from_le_bytes([
            bytes[24], bytes[25], bytes[26], bytes[27], bytes[28], bytes[29], bytes[30], bytes[31],
        ]);

        let footer = Self {
            root_offset,
            transaction_id,
            checksum,
            previous_footer_offset,
        };

        if footer.compute_checksum() != checksum {
            return Err(ZooError::InvalidChecksum);
        }

        Ok(footer)
    }

    pub fn to_bytes(&self) -> [u8; FOOTER_SIZE] {
        let mut bytes = [0u8; FOOTER_SIZE];

        bytes[0..8].copy_from_slice(&self.root_offset.to_le_bytes());
        bytes[8..16].copy_from_slice(&self.transaction_id.to_le_bytes());
        bytes[16..24].copy_from_slice(&self.checksum.to_le_bytes());
        bytes[24..32].copy_from_slice(&self.previous_footer_offset.to_le_bytes());
        bytes[56..64].copy_from_slice(&MAGIC);

        bytes
    }

    pub fn is_valid(&self) -> bool {
        self.compute_checksum() == self.checksum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_footer_roundtrip() {
        let footer = FileFooter::new(1024, 1, 0);
        let bytes = footer.to_bytes();
        let parsed = FileFooter::from_bytes(&bytes).unwrap();

        assert_eq!(parsed.root_offset, 1024);
        assert_eq!(parsed.transaction_id, 1);
        assert_eq!(parsed.previous_footer_offset, 0);
        assert!(parsed.is_valid());
    }

    #[test]
    fn test_footer_with_previous() {
        let footer = FileFooter::new(2048, 2, 64);
        let bytes = footer.to_bytes();
        let parsed = FileFooter::from_bytes(&bytes).unwrap();

        assert_eq!(parsed.root_offset, 2048);
        assert_eq!(parsed.transaction_id, 2);
        assert_eq!(parsed.previous_footer_offset, 64);
    }

    #[test]
    fn test_footer_invalid_magic() {
        let mut bytes = [0u8; FOOTER_SIZE];
        bytes[56..64].copy_from_slice(b"BADMAGIC");

        let result = FileFooter::from_bytes(&bytes);
        assert!(matches!(result, Err(ZooError::InvalidMagic)));
    }

    #[test]
    fn test_footer_invalid_checksum() {
        let footer = FileFooter::new(1024, 1, 0);
        let mut bytes = footer.to_bytes();

        bytes[16] ^= 0xFF;

        let result = FileFooter::from_bytes(&bytes);
        assert!(matches!(result, Err(ZooError::InvalidChecksum)));
    }

    #[test]
    fn test_footer_is_valid() {
        let footer = FileFooter::new(1024, 1, 0);
        assert!(footer.is_valid());

        let mut invalid_footer = footer.clone();
        invalid_footer.checksum = 0;
        assert!(!invalid_footer.is_valid());
    }
}
