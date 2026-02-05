pub const MAGIC: [u8; 8] = [0x5A, 0x4F, 0x4F, 0x01, 0x0D, 0x0A, 0x00, 0x00];
pub const VERSION: u32 = 1;
pub const HEADER_SIZE: usize = 64;
pub const FOOTER_SIZE: usize = 64;
pub const ALIGNMENT: usize = 64;

pub const MAX_STRING_LENGTH: u64 = u32::MAX as u64;
pub const MAX_BINARY_LENGTH: u64 = u32::MAX as u64;
pub const MAX_ARRAY_COUNT: u64 = u32::MAX as u64;
pub const MAX_OBJECT_COUNT: u64 = u32::MAX as u64;
pub const MAX_PACKED_COUNT: u64 = u32::MAX as u64;
pub const MAX_FILE_SIZE: u64 = (1 << 48) - 1;
pub const MAX_NESTING_DEPTH: u8 = 255;
pub const MAX_ALLOCATION_SIZE: usize = 512 * 1024 * 1024;

// Writer buffer and cache limits
pub const MAX_BUFFER_SIZE: usize = 10 * 1024 * 1024; // 10MB
pub const MAX_STRING_CACHE_ENTRIES: usize = 100_000; // Maximum entries in string LRU cache
