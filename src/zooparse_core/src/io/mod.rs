mod builder;
mod reader;
pub mod value_ref;
pub mod writer;

pub use builder::BigListBuilder;
pub use reader::ZooReader;
pub use value_ref::ValueRef;
pub use writer::ZooWriter;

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
        // pos is relative to slice, so real offset is search_start + pos.
        // MAGIC is at the end of the 64-byte footer (bytes 56-63).
        if pos >= 56 {
            let footer_offset = (search_start + pos - 56) as u64;

            if footer_offset + FOOTER_SIZE as u64 <= size as u64 {
                let footer_bytes: &[u8; FOOTER_SIZE] = bytes
                    [footer_offset as usize..(footer_offset + FOOTER_SIZE as u64) as usize]
                    .try_into()
                    .map_err(|_| ZooError::InvalidMagic)?; // Should not happen

                if let Ok(footer) = FileFooter::from_bytes(footer_bytes) {
                    return Ok((footer, footer_offset));
                }
            }
        }
    }

    Err(ZooError::NoValidFooter)
}
