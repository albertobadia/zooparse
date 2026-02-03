# ADR-0006: Footer Chain

## Status

Accepted

## Context

With append-only storage, we need to:
- Find the latest valid state quickly
- Handle incomplete writes gracefully
- Support history/versioning

Options considered:
1. **Single footer at fixed offset** - Simple, but no history
2. **Footer index** - Fast lookup, but adds complexity
3. **Footer chain** - Simple, self-describing

## Decision

Use a linked chain of footers:
- Each footer contains offset to previous footer
- First footer has previous_offset = 0
- Reader scans from end to find valid footer

## Consequences

### Positive
- Self-describing structure
- History naturally preserved
- Easy recovery from corruption
- No separate index to maintain

### Negative
- O(n) scan to find valid footer (n = footer count)
- Must read entire chain for full history
- Footers consume space (64 bytes each)

## Footer Structure

```
┌─────────────────────────────────────────────────────────────┐
│  root_offset (8B)  │  transaction_id (8B)  │  checksum (8B) │
├─────────────────────────────────────────────────────────────┤
│  previous_footer_offset (8B)  │       reserved (32B)        │
└─────────────────────────────────────────────────────────────┘
```

## Checksum

XXHash64 of (root_offset, transaction_id, previous_footer_offset).

Provides:
- Fast computation
- Good collision resistance
- Detection of corrupted footers

## Scanning Algorithm

```rust
fn find_valid_footer(mmap: &Mmap) -> Result<(Footer, u64)> {
    let mut offset = file_size - FOOTER_SIZE;
    
    loop {
        let footer = Footer::from_bytes(&mmap[offset..]);
        if footer.checksum_valid() {
            return Ok((footer, offset));
        }
        offset -= FOOTER_SIZE;  // Try previous position
    }
}
```
