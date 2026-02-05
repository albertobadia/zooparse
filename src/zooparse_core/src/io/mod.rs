mod builder;
pub(crate) mod cache;
mod reader;
pub mod value_ref;
pub mod writer;

pub use builder::BigListBuilder;
pub(crate) use cache::{ShardedTinyCache, TinyCache};
pub use reader::ZooReader;
pub use value_ref::ValueRef;
pub use writer::ZooWriter;

/// Prefetch a memory address for reading.
/// Currently optimized for ARM64 and x86_64.
#[inline(always)]
pub(crate) fn prefetch_read(ptr: *const u8) {
    #[cfg(target_arch = "aarch64")]
    {
        let _ = ptr;
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        std::arch::x86_64::_mm_prefetch(ptr as *const i8, std::arch::x86_64::_MM_HINT_T0);
    }
}

use crate::constants::{FOOTER_SIZE, HEADER_SIZE, MAGIC};
use crate::error::{Result, ZooError};
use crate::types::FileFooter;

pub(crate) fn find_footer_in_bytes(bytes: &[u8]) -> Result<(FileFooter, u64)> {
    let size = bytes.len();
    if size < HEADER_SIZE + FOOTER_SIZE {
        return Err(ZooError::FileTooSmall);
    }

    let search_start = HEADER_SIZE;
    let slice = &bytes[search_start..size];

    // Search backwards for the MAGIC number at the end of the footer.
    if let Some(pos) = slice.windows(8).rposition(|window| window == MAGIC) {
        // MAGIC is at the end of the 64-byte footer (bytes 56-63 relative to footer start).
        // Verification: pos must be at least 56 to allow a full footer after search_start.
        if pos >= 56 {
            let footer_offset = (search_start + pos - 56) as u64;

            // Ensure the footer doesn't overlap with the header and fits within the slice.
            if footer_offset >= HEADER_SIZE as u64
                && footer_offset + FOOTER_SIZE as u64 <= size as u64
            {
                let footer_bytes: &[u8; FOOTER_SIZE] = bytes
                    [footer_offset as usize..(footer_offset + FOOTER_SIZE as u64) as usize]
                    .try_into()
                    .map_err(|_| ZooError::InvalidMagic)?;

                if let Ok(footer) = FileFooter::from_bytes(footer_bytes) {
                    return Ok((footer, footer_offset));
                }
            }
        }
    }

    Err(ZooError::NoValidFooter)
}

/// Aligns a value to the next 64-byte boundary.
#[inline]
pub(crate) fn align_to_64(offset: u64) -> u64 {
    (offset + 63) & !63
}
