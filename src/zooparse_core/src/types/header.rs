use crate::constants::{HEADER_SIZE, MAGIC, VERSION};
use crate::error::{Result, ZooError};

#[derive(Debug, Clone)]
pub struct FileHeader {
    pub file_uuid: [u8; 16],
    pub created_at: u64,
}

impl FileHeader {
    pub fn new(file_uuid: [u8; 16], created_at: u64) -> Self {
        Self {
            file_uuid,
            created_at,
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

        Ok(Self {
            file_uuid,
            created_at,
        })
    }

    pub fn to_bytes(&self) -> [u8; HEADER_SIZE] {
        let mut bytes = [0u8; HEADER_SIZE];

        bytes[0..8].copy_from_slice(&MAGIC);
        bytes[8..24].copy_from_slice(&self.file_uuid);
        bytes[24..32].copy_from_slice(&self.created_at.to_le_bytes());
        bytes[32..36].copy_from_slice(&VERSION.to_le_bytes());

        bytes
    }
}
