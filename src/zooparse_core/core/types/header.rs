use crate::core::constants::{HEADER_SIZE, MAGIC, VERSION};
use crate::core::error::{Result, ZooError};

#[derive(Debug, Clone)]
pub struct FileHeader {
    pub file_uuid: [u8; 16],
    pub created_at: u64,
    pub flat_index_offset: u64,
}

impl FileHeader {
    pub fn new(file_uuid: [u8; 16], created_at: u64) -> Self {
        Self {
            file_uuid,
            created_at,
            flat_index_offset: 0,
        }
    }

    pub fn from_bytes(bytes: &[u8; HEADER_SIZE]) -> Result<Self> {
        if bytes[0..8] != MAGIC {
            return Err(ZooError::InvalidMagic);
        }

        let version = u32::from_le_bytes([bytes[32], bytes[33], bytes[34], bytes[35]]);
        if version != VERSION {
            return Err(ZooError::UnsupportedVersion(version));
        }

        let mut file_uuid = [0u8; 16];
        file_uuid.copy_from_slice(&bytes[8..24]);

        let created_at = u64::from_le_bytes([
            bytes[24], bytes[25], bytes[26], bytes[27], bytes[28], bytes[29], bytes[30], bytes[31],
        ]);

        let flat_index_offset = u64::from_le_bytes([
            bytes[36], bytes[37], bytes[38], bytes[39], bytes[40], bytes[41], bytes[42], bytes[43],
        ]);

        Ok(Self {
            file_uuid,
            created_at,
            flat_index_offset,
        })
    }

    pub fn to_bytes(&self) -> [u8; HEADER_SIZE] {
        let mut bytes = [0u8; HEADER_SIZE];

        bytes[0..8].copy_from_slice(&MAGIC);
        bytes[8..24].copy_from_slice(&self.file_uuid);
        bytes[24..32].copy_from_slice(&self.created_at.to_le_bytes());
        bytes[32..36].copy_from_slice(&VERSION.to_le_bytes());
        bytes[36..44].copy_from_slice(&self.flat_index_offset.to_le_bytes());

        bytes
    }

    pub fn has_flat_index(&self) -> bool {
        self.flat_index_offset != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_header_roundtrip() {
        let uuid: [u8; 16] = [
            0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E,
            0x0F, 0x10,
        ];
        let created_at = 1234567890;

        let header = FileHeader::new(uuid, created_at);
        let bytes = header.to_bytes();
        let parsed = FileHeader::from_bytes(&bytes).unwrap();

        assert_eq!(parsed.file_uuid, uuid);
        assert_eq!(parsed.created_at, created_at);
        assert_eq!(parsed.flat_index_offset, 0);
        assert!(!parsed.has_flat_index());
    }

    #[test]
    fn test_header_with_flat_index() {
        let uuid: [u8; 16] = [
            0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E,
            0x0F, 0x10,
        ];
        let created_at = 1234567890;

        let mut header = FileHeader::new(uuid, created_at);
        header.flat_index_offset = 0x12345678;

        let bytes = header.to_bytes();
        let parsed = FileHeader::from_bytes(&bytes).unwrap();

        assert_eq!(parsed.flat_index_offset, 0x12345678);
        assert!(parsed.has_flat_index());
    }

    #[test]
    fn test_header_invalid_magic() {
        let mut bytes = [0u8; HEADER_SIZE];
        bytes[0..8].copy_from_slice(b"BADMAGIC");

        let result = FileHeader::from_bytes(&bytes);
        assert!(matches!(result, Err(ZooError::InvalidMagic)));
    }

    #[test]
    fn test_header_unsupported_version() {
        let mut bytes = [0u8; HEADER_SIZE];
        bytes[0..8].copy_from_slice(&MAGIC);
        bytes[32..36].copy_from_slice(&99u32.to_le_bytes());

        let result = FileHeader::from_bytes(&bytes);
        assert!(matches!(result, Err(ZooError::UnsupportedVersion(99))));
    }
}
