use crate::core::types::ZooType;

#[derive(Debug, thiserror::Error)]
pub enum ZooError {
    #[error("Invalid magic bytes")]
    InvalidMagic,

    #[error("Unsupported format version {0} (expected 1)")]
    UnsupportedVersion(u32),

    #[error("Invalid footer checksum")]
    InvalidChecksum,

    #[error("Invalid UTF-8 in string at offset {0}")]
    InvalidUtf8(u64),

    #[error("Invalid tag byte: 0x{0:02X}")]
    InvalidTag(u8),

    #[error("Offset {0} out of bounds (file size: {1})")]
    OffsetOutOfBounds(u64, u64),

    #[error("Memory access out of bounds: position {0}, size {1}")]
    OutOfBounds(usize, usize),

    #[error("Max nesting depth exceeded ({0} levels)")]
    MaxNestingExceeded(u8),

    #[error("Allocation limit exceeded: requested {0} bytes, limit is {1}")]
    AllocationLimitExceeded(usize, usize),

    #[error("String/Binary length exceeds limit: {0}")]
    LengthExceedsLimit(u64),

    #[error("Array/Object count exceeds limit: {0}")]
    CountExceedsLimit(u64),

    #[error("Duplicate key in object: {0}")]
    DuplicateKey(String),

    #[error("Object keys not sorted")]
    KeysNotSorted,

    #[error("Root must be Object or Array, found {0:?}")]
    InvalidRootType(ZooType),

    #[error("File appears corrupted: trailing garbage after footer")]
    TrailingGarbage,

    #[error("No valid footer found")]
    NoValidFooter,

    #[error("File too small to contain header and footer")]
    FileTooSmall,

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, ZooError>;
